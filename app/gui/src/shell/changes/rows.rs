//! The popover's rows, each under the id of its change, so a row keeps
//! its sizes and its remove button's focus when a row above it goes.

use egui::{Id, Label, Response, Ui};
use toolbox_core::domains::AurPackages;
use toolbox_core::{ChangeView, Domain as _, Outcome};
use toolbox_gui_kit::fonts::{BODY, Weight};
use toolbox_gui_kit::widgets::{
    Tone, first_click, focus_as_keyboard, focus_from_keyboard, icon_button, rich, split_row, tag,
};
use toolbox_gui_kit::{UiExt as _, icons, tokens};
use toolbox_plan::PackageName;

use super::{BuildNote, back, build};
use crate::command::{AppCommand, CommandSender};
use crate::i18n;
use crate::i18n::Arg;
use crate::i18n::changes::sentence;

/// Every row. A row the keyboard removed hands the focus to the remove
/// button of the row that takes its place, or of the last row when it was
/// the last. The popover goes with the last change, see [`back`].
pub(super) fn list(
    ui: &mut Ui,
    changes: &[ChangeView],
    notes: &[(PackageName, BuildNote)],
    commands: &CommandSender,
) {
    let focused = ui.data_mut(|data| data.remove_temp::<usize>(focused_id()));
    let heir = focused.map(|index| index.min(changes.len().saturating_sub(1)));

    for (index, change) in changes.iter().enumerate() {
        let note = (change.domain == AurPackages::ID)
            .then(|| notes.iter().find(|(name, _)| name.as_str() == change.key))
            .flatten()
            .map(|(_, note)| note);

        let remove = ui
            .push_id((change.domain, &change.key), |ui| {
                row(ui, change, note, commands)
            })
            .inner;

        // Outside the row's scope, which would add the spacing after its
        // last widget to its height.
        ui.add_space(ui.tokens().sizes.tight_gap);
        if heir == Some(index) {
            focus_as_keyboard(ui.ctx(), remove.id);
        }

        if remove.clicked() && focus_from_keyboard(ui, &remove) {
            if changes.len() > 1 {
                ui.data_mut(|data| data.insert_temp(focused_id(), index));
            } else {
                back::left_by_keyboard(ui.ctx());
            }
        }
    }
}

/// The row's remove button.
fn row(
    ui: &mut Ui,
    change: &ChangeView,
    note: Option<&BuildNote>,
    commands: &CommandSender,
) -> Response {
    let ctx = ui.ctx().clone();
    let tokens = tokens::current(&ctx);
    let words = sentence(&ctx, &change.summary);
    let remove = i18n::text_with(&ctx, "changes-remove", &[("change", Arg::from(&words))]);

    let ((), button) = split_row(
        ui,
        tokens.sizes.remove_width,
        |ui| {
            ui.horizontal_top(|ui| {
                let cell = tokens.sizes.dot_cell;
                let (dot, _) = ui.allocate_exact_size(cell, egui::Sense::hover());
                ui.painter()
                    .circle_filled(dot.center(), cell.x / 2.0, tokens.accent);
                ui.vertical(|ui| {
                    ui.add(Label::new(rich(ui, &words, Weight::Regular, BODY, tokens.text)).wrap());
                    if let Some(note) = note {
                        build::lines(ui, &change.key, note);
                    }

                    match change.outcome {
                        Outcome::Failed { step: _ } => {
                            tag(ui, &i18n::text(&ctx, "change-unfinished"), Tone::Warning);
                        }
                        Outcome::Started => {
                            tag(ui, &i18n::text(&ctx, "change-cut-off"), Tone::Warning);
                        }
                        Outcome::NotRun => {
                            tag(ui, &i18n::text(&ctx, "change-not-run"), Tone::Neutral);
                        }
                        Outcome::Untried | Outcome::Succeeded => {}
                    }
                });
            });
        },
        |ui| {
            let button = first_click(icon_button(ui, icons::WINDOW_CLOSE, &remove));
            if button.clicked() {
                commands.send(AppCommand::RemoveChange {
                    domain: change.domain,
                    key: change.key.clone(),
                });
            }

            button
        },
    );

    button
}

/// The index of the row whose remove button takes the focus next: the one
/// that takes the place of a removed row.
fn focused_id() -> Id {
    Id::unique("toolbox_gui::changes::focused_row")
}
