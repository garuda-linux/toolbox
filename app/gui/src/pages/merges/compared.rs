//! A copy beside the file in use, as a merge tool shows the two: the picks
//! of all changes at once above them, a pick per change between them and
//! the answers at the dialog's foot.

use egui::{ScrollArea, Sense, TextStyle, Ui, vec2};
use toolbox_core::features::merges::{
    CachedComparison, Comparison, Pick, Row, any_queued, edit_start,
};
use toolbox_gui_kit::UiExt as _;
use toolbox_gui_kit::fonts::{BODY, Weight};
use toolbox_gui_kit::widgets::{
    ButtonKind, Confirmation, PillButton, Side, SidePick, Sides, above_answers,
    confirm_buttons_why, rich, show_paged,
};
use toolbox_plan::{CopyKind, InvalidConfigTextError, MergeCopy, Resolution};

use super::detail::Files;
use super::{cancel, take_id};
use crate::i18n::{self, Arg};

/// Unchanged lines shown before and after a change, as `diff -u` does.
const CONTEXT: usize = 3;

/// The files keep so many lines in a window too low for the words above them.
const LEAST_ROWS: f32 = 5.0;

/// What the user asked of the comparison this frame.
pub(super) enum Asked {
    /// The pick of one change, by its number.
    Pick(usize, Pick),
    All(Pick),
    /// The editor, starting from this text.
    Edit(String),
    Queue(Resolution),
}

type Merged = Result<Resolution, InvalidConfigTextError>;

pub(super) fn show(
    ui: &mut Ui,
    files: &Files<'_>,
    picks: &[Pick],
    cached: &mut CachedComparison,
    words: impl FnOnce(&mut Ui),
) -> Option<Asked> {
    let (comparison, merged) = cached.resolved(picks);
    let (picked, queued) = ui
        .push_id(files.copy.as_str(), |ui| {
            above_answers(
                ui,
                |ui| {
                    words(ui);
                    let all = every_change(ui, files, comparison, picks, merged);
                    ui.add_space(ui.tokens().sizes.control_gap);
                    let one = columns(ui, files.copy, picks, comparison);
                    all.or(one)
                },
                |ui| answers(ui, any_queued(files.context.changes), merged),
            )
        })
        .inner;

    picked.or(queued)
}

/// How many changes are taken, and the buttons that pick every change at
/// once or open the editor.
fn every_change(
    ui: &mut Ui,
    files: &Files<'_>,
    comparison: &Comparison,
    picks: &[Pick],
    merged: &Merged,
) -> Option<Asked> {
    let ctx = ui.ctx().clone();
    let label = |id: &str| i18n::text(&ctx, id);
    let taken = i18n::text_with(
        &ctx,
        "home-merges-taken",
        &[
            ("taken", Arg::from(comparison.taken(picks))),
            ("count", Arg::from(comparison.changes())),
        ],
    );

    let mut asked = None;
    ui.horizontal_wrapped(|ui| {
        ui.label(rich(ui, &taken, Weight::Plain, BODY, ui.tokens().secondary));

        if PillButton::new(&label("home-merges-keep-all"), ButtonKind::Soft)
            .show(ui)
            .clicked()
        {
            asked = Some(Asked::All(Pick::Keep));
        }

        if PillButton::new(&label("home-merges-take-all"), ButtonKind::Soft)
            .show(ui)
            .clicked()
        {
            asked = Some(Asked::All(Pick::Take));
        }

        if PillButton::new(&label("home-merges-edit"), ButtonKind::Soft)
            .show(ui)
            .clicked()
        {
            asked = Some(Asked::Edit(edit_start(
                merged.as_ref().ok(),
                files.current,
                files.copied,
            )));
        }
    });

    asked
}

const fn side_id(kind: CopyKind) -> &'static str {
    match kind {
        CopyKind::Saved | CopyKind::OlderSave => "home-merges-side-saved",
        CopyKind::New | CopyKind::Orig => "home-merges-side-new",
    }
}

/// The two files in columns down to the answers. Returns the pick the user
/// made this frame.
fn columns(
    ui: &mut Ui,
    copy: &MergeCopy,
    picks: &[Pick],
    comparison: &Comparison,
) -> Option<Asked> {
    let ctx = ui.ctx().clone();
    let current_title = i18n::text(&ctx, "home-merges-side-current");
    let copy_title = i18n::text(&ctx, side_id(copy.kind()));

    let least = ui.text_style_height(&TextStyle::Monospace) * LEAST_ROWS;

    Sides::show(ui, |sides| sides.heading([&current_title, &copy_title]));
    show_paged(
        ui,
        ScrollArea::vertical()
            .id_salt(("toolbox_gui::home::merges::changes", copy.as_str()))
            .min_scrolled_height(least)
            .auto_shrink([false, false]),
        |ui| Sides::show(ui, |sides| rows(sides, &ctx, copy, comparison, picks)),
    )
    .inner
}

fn rows(
    sides: &mut Sides<'_>,
    ctx: &egui::Context,
    copy: &MergeCopy,
    comparison: &Comparison,
    picks: &[Pick],
) -> Option<Asked> {
    let keep = i18n::text(ctx, "home-merges-keep");
    let take = i18n::text(ctx, take_id(copy.kind()));
    let mut asked = None;
    let mut change = 0;

    for row in comparison.rows(CONTEXT) {
        match row {
            Row::Same(text) => sides.same(text),
            Row::Hidden(count) => sides.note(&i18n::text_with(
                ctx,
                "home-merges-unchanged",
                &[("count", Arg::from(count))],
            )),
            Row::Change {
                current,
                copy: copied,
            } => {
                let name = i18n::text_with(
                    ctx,
                    "home-merges-change",
                    &[("number", Arg::from(change + 1))],
                );

                let pick = SidePick {
                    name: &name,
                    sides: [
                        Side {
                            value: Pick::Keep,
                            label: &keep,
                            text: current,
                        },
                        Side {
                            value: Pick::Take,
                            label: &take,
                            text: copied,
                        },
                    ],
                    current: picks.get(change).copied().unwrap_or_default(),
                };

                if let Some(picked) = sides.pick((copy.as_str(), change), pick) {
                    asked = Some(Asked::Pick(change, picked));
                }

                change += 1;
            }
        }
    }

    asked
}

/// Queue the Merge and Cancel, or Done once a merge waits, under a rule.
fn answers(ui: &mut Ui, done: bool, merged: &Merged) -> Option<Asked> {
    let ctx = ui.ctx().clone();
    let (rule, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(rule, 0.0, ui.tokens().outline);

    let invalid = merged
        .is_err()
        .then(|| i18n::text(&ctx, "home-merges-edit-invalid"));

    let leave = if done { "common-done" } else { "common-cancel" };
    let answer = confirm_buttons_why(
        ui,
        &i18n::text(&ctx, leave),
        &i18n::text(&ctx, "home-merges-queue-picks"),
        ButtonKind::Primary,
        invalid.as_deref(),
    );

    match (answer, merged) {
        (Some(Confirmation::Confirmed), Ok(resolution)) => Some(Asked::Queue(resolution.clone())),
        (Some(Confirmation::Cancelled), _) => {
            cancel().hold(ui.ctx(), ());
            None
        }
        (Some(Confirmation::Confirmed), Err(_)) | (None, _) => None,
    }
}
