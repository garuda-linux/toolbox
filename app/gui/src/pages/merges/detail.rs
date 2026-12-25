//! One copy against the file in use: what can be done with it, by how it
//! stands.

use egui::{Label, Ui};
use toolbox_core::features::merges::{Settled, any_queued, choice, mark, queued, settled};
use toolbox_gui_kit::UiExt as _;
use toolbox_gui_kit::fonts::{BODY, SMALL, Weight};
use toolbox_gui_kit::widgets::{ButtonKind, Tone, banner, pill_button, queued_tag, rich};
use toolbox_plan::{ConfigText, MergeCopy, Resolution};
use toolbox_system::MergePair;

use super::compared::{self, Asked};
use super::{MergeDialog, take_file_id};
use crate::command::HomeCommand;
use crate::i18n;
use crate::i18n::Arg;
use crate::pages::PageContext;

/// The texts as read, the base of every choice made from them.
pub(super) struct Files<'a> {
    pub copy: &'a MergeCopy,
    pub current: Option<&'a str>,
    pub copied: &'a str,
    pub context: &'a PageContext<'a>,
    /// A merge waits in the queue, so the dialog is done and not cancelled.
    pub done: bool,
}

impl Files<'_> {
    pub fn queue(&self, resolution: Resolution) {
        self.context.commands.send(HomeCommand::Merge {
            copy: self.copy.clone(),
            choice: Some(choice(resolution, self.copied)),
        });
    }
}

pub(super) fn show(
    ui: &mut Ui,
    dialog: &mut MergeDialog,
    context: &PageContext<'_>,
    pair: &MergePair,
) {
    heading(ui, dialog, context, &pair.copy);

    let (copied, current) = match (&pair.copied, &pair.current) {
        (Ok(copied), Ok(current)) => (copied, current.as_ref()),
        (Err(_), _) | (_, Err(_)) => {
            let text = i18n::text(ui.ctx(), "home-merges-unreadable");
            banner(ui, Tone::Error, &text, &[]);
            return;
        }
    };

    let files = Files {
        copy: &pair.copy,
        current: current.map(ConfigText::as_str),
        copied: copied.as_str(),
        context,
        done: any_queued(context.changes),
    };

    // A comparison fills the dialog down to its answers, so what applying
    // does stands above it.
    let compares = compares(pair);
    if compares {
        note(ui, "home-merges-applied");
        ui.add_space(ui.tokens().sizes.card_gap);
    }

    standing_of(ui, dialog, &files);
    if !compares {
        ui.add_space(ui.tokens().sizes.card_gap);
        note(ui, "home-merges-applied");
    }
}

/// Whether both files read and differ, so the two stand side by side.
pub(super) fn compares(pair: &MergePair) -> bool {
    match (&pair.copied, &pair.current) {
        (Ok(copied), Ok(Some(current))) => {
            matches!(
                settled(&pair.copy, Some(current.as_str()), copied.as_str()),
                Settled::Differs { current: _ }
            )
        }
        (Ok(_), Ok(None)) | (Err(_), _) | (_, Err(_)) => false,
    }
}

/// The two files the view is about.
pub(super) fn names(ui: &mut Ui, copy: &MergeCopy) {
    let ctx = ui.ctx().clone();
    let heading = i18n::text_with(
        &ctx,
        "home-merges-pair",
        &[
            ("copy", Arg::from(copy.as_str())),
            ("file", Arg::from(copy.original().as_str())),
        ],
    );

    ui.add(Label::new(rich(ui, &heading, Weight::Medium, BODY, ui.tokens().text)).wrap());
}

fn heading(ui: &mut Ui, dialog: &mut MergeDialog, context: &PageContext<'_>, copy: &MergeCopy) {
    let ctx = ui.ctx().clone();
    names(ui, copy);

    if queued(context.changes, copy).is_some() {
        ui.horizontal(|ui| {
            let id = if dialog.by_hand.contains(copy) {
                "home-merges-queued-edited"
            } else {
                "home-merges-queued"
            };

            queued_tag(ui, &i18n::text(&ctx, id), Tone::Accent);
            let back = i18n::text(&ctx, "home-merges-take-back");
            if pill_button(ui, &back, ButtonKind::Ghost).clicked() {
                context.commands.send(HomeCommand::Merge {
                    copy: copy.clone(),
                    choice: None,
                });
                dialog.by_hand.remove(copy);
            }
        });
    }

    ui.add_space(ui.tokens().sizes.card_gap);
}

/// The text of the merge that waits in the queue.
fn typed(files: &Files<'_>) -> Option<String> {
    let merge = queued(files.context.changes, files.copy)?;
    let Resolution::Merged { text, current: _ } = &merge.resolution else {
        return None;
    };

    Some(text.as_str().to_owned())
}

fn standing_of(ui: &mut Ui, dialog: &mut MergeDialog, files: &Files<'_>) {
    let copy = files.copy;

    match settled(copy, files.current, files.copied) {
        Settled::Differs { current } => {
            dialog.compare(copy, current, files.copied);

            let picks = dialog.picks.get(copy).map_or(&[][..], Vec::as_slice);
            let Some(cached) = dialog.compared.get_mut(copy) else {
                return;
            };

            let changes = cached.comparison().changes();
            match compared::show(ui, files, picks, cached) {
                Some(Asked::Pick(change, pick)) => dialog.pick(copy, change, pick),
                Some(Asked::All(pick)) => dialog.pick_all(copy, changes, pick),
                Some(Asked::Edit(start)) => {
                    let kept = dialog
                        .by_hand
                        .contains(copy)
                        .then(|| typed(files))
                        .flatten();

                    dialog.edit(copy, kept.unwrap_or(start));
                }
                Some(Asked::Queue(resolution)) => {
                    files.queue(resolution);
                    dialog.queued(copy, false);
                }
                None => {}
            }
        }
        Settled::CurrentGone => {
            note(ui, "home-merges-gone");
            ui.horizontal(|ui| {
                let take = i18n::text(ui.ctx(), take_file_id(copy.kind()));
                if pill_button(ui, &take, ButtonKind::Soft).clicked() {
                    files.queue(Resolution::TakeCopy {
                        current: files.current.map(mark),
                    });
                }

                remove_button(ui, files);
            });
        }
        Settled::Same => {
            note(ui, "home-merges-same");
            remove_button(ui, files);
        }
        Settled::OlderSave => {
            note(ui, "home-merges-older");
            remove_button(ui, files);
        }
    }
}

fn note(ui: &mut Ui, id: &str) {
    let text = i18n::text(ui.ctx(), id);
    ui.add(
        Label::new(rich(
            ui,
            &text,
            Weight::Regular,
            SMALL,
            ui.tokens().secondary,
        ))
        .wrap(),
    );
}

fn remove_button(ui: &mut Ui, files: &Files<'_>) {
    if pill_button(
        ui,
        &i18n::text(ui.ctx(), "home-merges-remove"),
        ButtonKind::Soft,
    )
    .clicked()
    {
        files.queue(Resolution::KeepCurrent {
            current: files.current.map(mark),
        });
    }
}
