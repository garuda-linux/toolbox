//! The answers of a question: the confirm button and Cancel at a dialog's
//! foot, in KDE's order.

use egui::{Align, Layout, ScrollArea, Ui, vec2};

use super::super::buttons::{pill_width_with_icon, right_buttons};
use super::super::layout::{moved, remeasured};
use super::super::{ButtonKind, PillButton, pill_width, push_height, rich, scroll_by_page_keys};
use super::{Confirmation, focus};
use crate::fonts::{BODY, Weight};
use crate::icons::{self, Icon};
use crate::theme::show_scroll;
use crate::{UiExt as _, tokens};

/// A reason with less room beside the buttons, in heights of a button,
/// stands above them.
const LEAST_REASON: f32 = 4.0;

#[derive(Clone, Copy)]
struct Answers<'a> {
    cancel: &'a str,
    confirm: &'a str,
    kind: ButtonKind,
    icon: Option<Icon>,
}

/// `body` above `answers` in the room they leave, where it scrolls once it
/// is taller. Together they are no taller than they need.
///
/// The answers are as tall as they were in the last frame, as a reason
/// beside their buttons may wrap.
pub fn above_answers<B, R>(
    ui: &mut Ui,
    body: impl FnOnce(&mut Ui) -> B,
    answers: impl FnOnce(&mut Ui) -> R,
) -> (B, R) {
    let id = ui.scope_id().with("answers");
    let gap = ui.spacing().item_spacing.y;
    let kept = ui.data(|data| data.get_temp::<f32>(id));
    let taken = kept.unwrap_or_else(|| {
        let sizes = tokens::current(ui.ctx()).sizes;
        gap + sizes.dialog_gap + push_height(ui)
    });

    let room = (ui.available_height() - taken).max(0.0);
    let area = ScrollArea::vertical()
        .id_salt("body")
        .max_height(room)
        .min_scrolled_height(0.0)
        .auto_shrink([false, true]);

    let scrolled = show_scroll(ui, area, |ui| {
        let shown = body(ui);
        scroll_by_page_keys(ui, ui.clip_rect());
        shown
    });

    let shown = ui.scope(answers);
    let now = gap + shown.response.rect.height();
    if moved(taken, now) {
        ui.data_mut(|data| data.insert_temp(id, now));

        remeasured(ui, kept.is_none(), "the answers changed their height");
    }

    (scrolled.inner, shown.inner)
}

/// [`confirm_buttons`] of a destructive question whose affirmative answer
/// wears `icon`, for an action that has an icon of its own, or the standard
/// one.
pub fn confirm_buttons_iconed(
    ui: &mut Ui,
    cancel: &str,
    confirm: &str,
    icon: Option<Icon>,
) -> Option<Confirmation> {
    let answers = Answers {
        cancel,
        confirm,
        kind: ButtonKind::Danger,
        icon,
    };

    buttons(ui, answers, true, None)
}

/// The `confirm` button of `kind` and `cancel` at the dialog's right.
///
/// KDE's order puts the affirmative answer left of Cancel, which stays at
/// the far right while both fit in one row, and Tab reaches the answer
/// first. A destructive question passes [`ButtonKind::Danger`]. Enter gives
/// the answer, and Cancel to a destructive question.
pub fn confirm_buttons(
    ui: &mut Ui,
    cancel: &str,
    confirm: &str,
    kind: ButtonKind,
) -> Option<Confirmation> {
    confirm_buttons_when(ui, cancel, confirm, kind, true)
}

/// [`confirm_buttons`] whose `confirm` is greyed out unless `ready`, for a
/// form whose fields are not complete yet. Cancel always works.
pub fn confirm_buttons_when(
    ui: &mut Ui,
    cancel: &str,
    confirm: &str,
    kind: ButtonKind,
    ready: bool,
) -> Option<Confirmation> {
    let answers = Answers {
        icon: None,
        cancel,
        confirm,
        kind,
    };

    buttons(ui, answers, ready, None)
}

/// [`confirm_buttons_when`] that says `why` beside the buttons while
/// `confirm` waits, so a greyed out button never leaves the user guessing.
pub fn confirm_buttons_why(
    ui: &mut Ui,
    cancel: &str,
    confirm: &str,
    kind: ButtonKind,
    why: Option<&str>,
) -> Option<Confirmation> {
    let answers = Answers {
        icon: None,
        cancel,
        confirm,
        kind,
    };

    buttons(ui, answers, why.is_none(), why)
}

/// The answers of a dialog whose `confirm` runs at once instead of
/// queueing: it wears the icon of [`PillButton::runs_now`]. `why` shows
/// while it is not `ready`.
pub fn run_now_buttons(
    ui: &mut Ui,
    cancel: &str,
    confirm: &str,
    kind: ButtonKind,
    why: Option<&str>,
    ready: bool,
) -> Option<Confirmation> {
    let answers = Answers {
        icon: Some(icons::SYSTEM_RUN),
        cancel,
        confirm,
        kind,
    };

    buttons(ui, answers, ready, why.filter(|_| !ready))
}

fn confirm_button(text: &str, kind: ButtonKind, icon: Option<Icon>) -> PillButton<'_> {
    let button = PillButton::new(text, kind);
    icon.map_or(button, |icon| button.icon(icon))
}

fn buttons(
    ui: &mut Ui,
    answers: Answers<'_>,
    ready: bool,
    why: Option<&str>,
) -> Option<Confirmation> {
    let Answers {
        cancel,
        confirm,
        kind,
        icon,
    } = answers;

    let tokens = tokens::current(ui.ctx());
    let sizes = tokens.sizes;
    let confirm_icon = icon.or_else(|| confirm_icon(kind));
    let confirm_width = match confirm_icon {
        Some(_) => pill_width_with_icon(ui, confirm),
        None => pill_width(ui, confirm),
    };

    let widths = [confirm_width, pill_width_with_icon(ui, cancel)];
    let taken = widths
        .map(|width| width + sizes.control_gap)
        .iter()
        .sum::<f32>();

    let room = (ui.available_width() - taken).max(0.0);
    let text = why.map(|why| rich(ui, why, Weight::Plain, BODY, tokens.secondary));
    let narrow = room < push_height(ui) * LEAST_REASON;
    ui.add_space(sizes.dialog_gap);
    if narrow && let Some(text) = text.clone() {
        ui.add(egui::Label::new(text).wrap());
    }

    let pills = |row: &mut Ui| {
        let enter = focus::enter_answers(row);
        let dangerous = kind == ButtonKind::Danger;
        let answer = row
            .enabled_ui(ready, |cell| {
                confirm_button(confirm, kind, confirm_icon).show(cell)
            })
            .inner;

        // egui leaves a disabled button out of the Tab order, so a screen
        // reader finds the reason only in its description.
        if let Some(why) = why {
            row.ctx()
                .accesskit_node_builder(answer.id, |node| node.set_description(why));
        }

        let confirmed = answer.clicked();
        if confirmed || (enter && ready && !dangerous) {
            return Some(Confirmation::Confirmed);
        }

        let cancelled = PillButton::new(cancel, ButtonKind::Soft)
            .icon(icons::DIALOG_CANCEL)
            .show(row)
            .clicked();

        (cancelled || (enter && dangerous)).then_some(Confirmation::Cancelled)
    };

    let Some(text) = text.filter(|_| !narrow) else {
        return right_buttons(ui, &widths, pills);
    };

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = sizes.control_gap;

        // As tall as the buttons, so a one-line hint centres on them. The
        // row's own spacing follows it, no added gap.
        let line = Layout::left_to_right(Align::Center);
        ui.allocate_ui_with_layout(vec2(room, push_height(ui)), line, |ui| {
            ui.set_width(room);
            ui.add(egui::Label::new(text).wrap());
        });

        pills(ui)
    })
    .inner
}

/// The standard icon of the affirmative answer, as KDE's `KStandardGuiItem`
/// gives it. A Danger answer is KDE's delete item, a Soft one is no standard
/// answer.
const fn confirm_icon(kind: ButtonKind) -> Option<Icon> {
    match kind {
        ButtonKind::Accent | ButtonKind::Primary => Some(icons::DIALOG_OK),
        ButtonKind::Danger => Some(icons::EDIT_DELETE),
        ButtonKind::Soft | ButtonKind::Ghost => None,
    }
}
