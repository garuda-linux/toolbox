//! Home's dialog of pacman's copies. Every choice joins the queue.

mod compared;
mod detail;
mod edit;

use std::collections::BTreeMap;

use egui::{Context, Id, Label, Layout, ScrollArea, Ui, vec2};
use toolbox_core::features::merges::{CachedComparison, Pick};
use toolbox_gui_kit::fonts::{BODY, Weight};
use toolbox_gui_kit::theme::show_scroll;
use toolbox_gui_kit::widgets::{
    DialogWidth, Modal, NavLook, NavWidth, Pending, Tone, nav_row, rich,
};
use toolbox_gui_kit::{UiExt as _, icons};
use toolbox_plan::{CopyKind, MergeCopy};
use toolbox_system::MergePair;

use crate::command::HomeCommand;
use crate::home::Home;
use crate::i18n;
use crate::pages::PageContext;
use crate::pages::rows::read_again_banner;

/// Wide enough for `/etc/mkinitcpio.conf`, a longer path is cut.
const LIST_WIDTH: f32 = 240.0;

/// The list and a copy's few lines and answers in a medium dialog. A
/// longer list scrolls.
const SHORT_HEIGHT: f32 = 220.0;

#[derive(Debug, Default)]
pub(super) struct MergeDialog {
    shown: usize,
    picks: BTreeMap<MergeCopy, Vec<Pick>>,
    editing: Option<(MergeCopy, String)>,
    /// Built again only when a text changed, never once per frame.
    compared: BTreeMap<MergeCopy, CachedComparison>,
}

impl MergeDialog {
    fn compare(&mut self, copy: &MergeCopy, current: &str, copied: &str) {
        let held = self
            .compared
            .get(copy)
            .is_some_and(|cached| cached.comparison().holds(current, copied));

        if !held {
            self.compared.insert(
                copy.clone(),
                CachedComparison::new(current.to_owned(), copied.to_owned()),
            );
        }
    }

    fn pick(&mut self, copy: &MergeCopy, index: usize, pick: Pick) {
        let picks = self.picks.entry(copy.clone()).or_default();
        if picks.len() <= index {
            picks.resize(index + 1, Pick::Keep);
        }

        if let Some(slot) = picks.get_mut(index) {
            *slot = pick;
        }
    }

    fn pick_all(&mut self, copy: &MergeCopy, changes: usize, pick: Pick) {
        self.picks.insert(copy.clone(), vec![pick; changes]);
    }

    fn edits(&self, copy: &MergeCopy) -> bool {
        self.editing
            .as_ref()
            .is_some_and(|(edited, _)| edited == copy)
    }

    fn fills_window(&self, pair: &MergePair) -> bool {
        self.edits(&pair.copy) || detail::compares(pair)
    }
}

pub fn open(dialog: &mut Option<MergeDialog>, context: &PageContext<'_>) {
    *dialog = Some(MergeDialog::default());
    context.commands.send(HomeCommand::ReadMerges);
}

/// Whether the user closed the dialog.
pub fn show(dialog: &mut MergeDialog, ctx: &Context, context: &PageContext<'_>) -> bool {
    let title = i18n::text(ctx, "home-merges-title");
    let close = i18n::text(ctx, "dialog-close");
    let pairs = context.service::<Home>().merges().pairs();

    let modal = Modal::new(Id::unique("toolbox_gui::home::merges"), &title).title_bar(&close);

    // Two files side by side or the editor need the window. A copy that only
    // has a line and an answer fits beside the list in a medium dialog, a
    // line that the files are read, or that none is left, in a small one.
    let fills = match pairs.get() {
        Some(pairs) if !pairs.is_empty() => {
            dialog.shown = dialog.shown.min(pairs.len() - 1);
            Some(
                pairs
                    .get(dialog.shown)
                    .is_some_and(|pair| dialog.fills_window(pair)),
            )
        }
        Some(_) | None => None,
    };

    let modal = match fills {
        Some(true) => modal.width(DialogWidth::Window).full_height(),
        Some(false) => modal.width(DialogWidth::Medium),
        None => modal.width(DialogWidth::Small),
    };

    let closed = modal
        .show(ctx, |ui| match pairs.get() {
            Some(pairs) if !pairs.is_empty() => {
                body(ui, dialog, context, pairs, fills == Some(true));
            }
            Some(_) => {
                let none = i18n::text(ctx, "home-merges-none");
                ui.label(rich(
                    ui,
                    &none,
                    Weight::Regular,
                    BODY,
                    ui.tokens().secondary,
                ));
            }
            None if pairs.error().is_some() => {
                let failed = i18n::text(ctx, "home-merges-failed");
                if read_again_banner(ui, Tone::Error, &failed, true) {
                    context.commands.send(HomeCommand::ReadMerges);
                }
            }
            None => {
                ui.loading(&i18n::text(ctx, "home-merges-reading"));
            }
        })
        .closed;

    let cancelled = cancel().get(ctx).is_some();
    if cancelled {
        cancel().release(ctx);
    }

    closed || cancelled
}

fn body(
    ui: &mut Ui,
    dialog: &mut MergeDialog,
    context: &PageContext<'_>,
    pairs: &[MergePair],
    fills: bool,
) {
    let height = if fills {
        ui.available_height()
    } else {
        SHORT_HEIGHT
    };

    let row = vec2(ui.available_width(), height);

    ui.allocate_ui_with_layout(row, Layout::left_to_right(egui::Align::Min), |ui| {
        ui.allocate_ui_with_layout(
            vec2(LIST_WIDTH, height),
            Layout::top_down(egui::Align::Min),
            |ui| list(ui, dialog, context, pairs),
        );
        ui.separator();
        ui.vertical(|ui| {
            if let Some(pair) = pairs.get(dialog.shown) {
                if dialog.edits(&pair.copy) {
                    edit::show(ui, dialog, context, pair);
                } else {
                    detail::show(ui, dialog, context, pair);
                }
            }
        });
    });
}

fn list(ui: &mut Ui, dialog: &mut MergeDialog, context: &PageContext<'_>, pairs: &[MergePair]) {
    let ctx = ui.ctx().clone();
    let heading = i18n::text(&ctx, "home-merges-files");
    ui.add(Label::new(rich(
        ui,
        &heading,
        Weight::SemiBold,
        BODY,
        ui.tokens().text,
    )));
    ui.add_space(ui.tokens().sizes.control_gap);

    let look = NavLook {
        width: NavWidth::Expanded,
        height: ui.tokens().sizes.nav_row_height,
    };

    show_scroll(
        ui,
        ScrollArea::vertical().id_salt("toolbox_gui::home::merges::list"),
        |ui| {
            for (index, pair) in pairs.iter().enumerate() {
                let queued = toolbox_core::features::merges::queued(context.changes, &pair.copy);
                let label = entry_label(&ctx, &pair.copy, queued.is_some());
                if nav_row(ui, icons::VCS_DIFF, &label, index == dialog.shown, look).clicked() {
                    dialog.shown = index;
                    dialog.editing = None;
                }
            }
        },
    );
}

fn entry_label(ctx: &Context, copy: &MergeCopy, queued: bool) -> String {
    let name = copy.original().as_str();

    if queued {
        let word = i18n::text(ctx, "home-merges-queued");
        format!("{name}, {word}")
    } else {
        name.to_owned()
    }
}

/// A saved copy is the user's own version coming back.
const fn take_id(kind: CopyKind) -> &'static str {
    match kind {
        CopyKind::Saved | CopyKind::OlderSave => "home-merges-take-saved",
        CopyKind::New | CopyKind::Orig => "home-merges-take-new",
    }
}

const fn take_file_id(kind: CopyKind) -> &'static str {
    match kind {
        CopyKind::Saved | CopyKind::OlderSave => "home-merges-restore-file",
        CopyKind::New | CopyKind::Orig => "home-merges-use-file",
    }
}

/// Cancel closes the dialog and keeps the queued changes, as the title's
/// close does.
pub(super) fn cancel() -> Pending<()> {
    Pending::new(Id::unique("toolbox_gui::home::merges::cancel"))
}
