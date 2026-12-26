//! The dialog of pacman's copies, which Home and Maintenance open. Every
//! choice joins the queue.

mod compared;
mod detail;
mod edit;

use std::collections::{BTreeMap, BTreeSet};

use edit::Edit;
use egui::{Context, Id, Label, Layout, ScrollArea, Ui, UiBuilder, vec2};
use toolbox_core::features::merges::{CachedComparison, Pick, queued};
use toolbox_gui_kit::fonts::{BODY, Weight};
use toolbox_gui_kit::theme::show_scroll;
use toolbox_gui_kit::widgets::{
    DialogWidth, Modal, NavLook, NavWidth, Pending, Select, Tone, loading_label, nav_row, rich,
};
use toolbox_gui_kit::{UiExt as _, icons};
use toolbox_plan::{CopyKind, MergeCopy};
use toolbox_system::MergePair;

use crate::command::HomeCommand;
use crate::home::Home;
use crate::i18n::{self, Arg};
use crate::pages::PageContext;
use crate::pages::configs::review::discard_edits;
use crate::pages::rows::read_again_banner;

/// Wide enough for `/etc/mkinitcpio.conf`, a longer path is cut.
const LIST_WIDTH: f32 = 240.0;

/// In a narrower window the list would leave each of the two columns less
/// than 200 points, so it becomes a dropdown above them.
const LEAST_LIST_WINDOW: f32 = 720.0;

/// The list and a copy's few lines and answers in a medium dialog. A
/// longer list scrolls.
const SHORT_HEIGHT: f32 = 220.0;

#[derive(Debug, Default)]
pub(super) struct MergeDialog {
    shown: usize,
    picks: BTreeMap<MergeCopy, Vec<Pick>>,
    /// The copies whose picks changed since they were last queued.
    unqueued: BTreeSet<MergeCopy>,
    /// The copies whose queued text was edited by hand, which no pick shows.
    by_hand: BTreeSet<MergeCopy>,
    /// The copies this dialog queued and did not take back.
    merged: BTreeSet<MergeCopy>,
    edits: BTreeMap<MergeCopy, Edit>,
    /// The user closed the dialog while it holds choices not queued yet.
    asks_to_discard: bool,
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
        self.unqueued.insert(copy.clone());
        let picks = self.picks.entry(copy.clone()).or_default();
        if picks.len() <= index {
            picks.resize(index + 1, Pick::Keep);
        }

        if let Some(slot) = picks.get_mut(index) {
            *slot = pick;
        }
    }

    fn pick_all(&mut self, copy: &MergeCopy, changes: usize, pick: Pick) {
        self.unqueued.insert(copy.clone());
        self.picks.insert(copy.clone(), vec![pick; changes]);
    }

    /// The choice for `copy` went into the queue, `by_hand` from the editor.
    fn queued(&mut self, copy: &MergeCopy, by_hand: bool) {
        self.unqueued.remove(copy);
        self.merged.insert(copy.clone());
        if by_hand {
            self.by_hand.insert(copy.clone());
        } else {
            self.by_hand.remove(copy);
        }
    }

    fn taken_back(&mut self, copy: &MergeCopy) {
        self.merged.remove(copy);
        self.by_hand.remove(copy);
    }

    /// Opens the editor on the text typed before, or else on `start`.
    fn edit(&mut self, copy: &MergeCopy, start: String) {
        self.edits
            .entry(copy.clone())
            .or_insert_with(|| Edit::new(start))
            .reopen();
    }

    fn edits(&self, pair: &MergePair) -> bool {
        pair.copied.is_ok()
            && pair.current.is_ok()
            && self.edits.get(&pair.copy).is_some_and(Edit::is_open)
    }

    fn fills_window(&self, pair: &MergePair) -> bool {
        self.edits(pair) || detail::compares(pair)
    }

    /// The files whose text the user typed and did not queue.
    fn typed(&self) -> impl Iterator<Item = &str> {
        self.edits
            .iter()
            .filter(|(_, edit)| edit.is_changed())
            .map(|(copy, _)| copy.original().as_str())
    }

    /// The files with a typed text or picks that are not in the queue. Picks
    /// that all keep the file count once the queue holds another merge.
    pub(super) fn undecided(&self) -> BTreeSet<&str> {
        let picked = self.unqueued.iter().filter(|copy| {
            let picks = self.picks.get(*copy);
            self.merged.contains(*copy) || picks.is_some_and(|picks| picks.contains(&Pick::Take))
        });

        self.typed()
            .chain(picked.map(|copy| copy.original().as_str()))
            .collect()
    }

    /// Whether the dialog goes, where `closed` says that the user closed it
    /// in this frame. Choices not queued yet go only once the user agreed.
    fn leaves(&mut self, ctx: &Context, closed: bool) -> bool {
        self.asks_to_discard |= closed;
        if !self.asks_to_discard {
            return false;
        }

        let files: Vec<&str> = self.undecided().into_iter().collect();

        if files.is_empty() {
            return true;
        }

        let body = i18n::text_with(
            ctx,
            "home-merges-discard-question",
            &[("files", Arg::from(&files.join(", ")))],
        );

        let asked = discard_edits(ctx, Id::unique("toolbox_gui::home::merges::discard"), &body);
        self.asks_to_discard = !asked.is_done();
        if asked.is_done() && !asked.is_confirmed() {
            for edit in self.edits.values_mut().filter(|edit| edit.is_open()) {
                edit.reopen();
            }
        }

        asked.is_confirmed()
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

    let mut modal = Modal::new(Id::unique("toolbox_gui::home::merges"), &title).title_bar(&close);
    if !dialog.edits.is_empty() || !dialog.unqueued.is_empty() {
        modal = modal.form();
    }

    // One comparison keeps the dialog large for every copy, else the next
    // click would land beside the shrunken dialog and close it.
    let fills = match pairs.get() {
        Some(pairs) if !pairs.is_empty() => {
            dialog.shown = dialog.shown.min(pairs.len() - 1);
            Some(pairs.iter().any(|pair| dialog.fills_window(pair)))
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
                ui.label(rich(ui, &none, Weight::Plain, BODY, ui.tokens().secondary));
            }
            None if pairs.error().is_some() => {
                let failed = i18n::text(ctx, "home-merges-failed");
                if read_again_banner(ui, Tone::Error, &failed, true) {
                    context.commands.send(HomeCommand::ReadMerges);
                }
            }
            None => {
                loading_label(ui, &i18n::text(ctx, "home-merges-reading"));
            }
        })
        .closed;

    let cancelled = cancel().get(ctx).is_some();
    if cancelled {
        cancel().release(ctx);
    }

    dialog.leaves(ctx, closed || cancelled)
}

fn body(
    ui: &mut Ui,
    dialog: &mut MergeDialog,
    context: &PageContext<'_>,
    pairs: &[MergePair],
    fills: bool,
) {
    if ui.ctx().content_rect().width() < LEAST_LIST_WINDOW {
        let shown = dialog.shown;
        let mut picked = None;
        chosen(ui, dialog, context, pairs, |ui| {
            picked = dropdown(ui, shown, context, pairs);
            ui.add_space(ui.tokens().sizes.card_gap);
        });

        dialog.shown = picked.unwrap_or(shown);
        return;
    }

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
        ui.vertical(|ui| chosen(ui, dialog, context, pairs, |_| {}));
    });
}

/// The shown copy under its `picker`, which scrolls with the words above a
/// comparison.
fn chosen(
    ui: &mut Ui,
    dialog: &mut MergeDialog,
    context: &PageContext<'_>,
    pairs: &[MergePair],
    picker: impl FnOnce(&mut Ui),
) {
    let Some(pair) = pairs.get(dialog.shown) else {
        return;
    };

    if dialog.edits(pair) {
        picker(ui);

        // It keeps the focus and the caret as the list beside it comes and goes.
        let place = UiBuilder::new().scope_id(Id::unique("toolbox_gui::home::merges::editor"));
        ui.scope_builder(place, |ui| edit::show(ui, dialog, context, pair));
    } else {
        detail::show(ui, dialog, context, pair, picker);
    }
}

/// Returns the copy the user picked this frame.
fn dropdown(
    ui: &mut Ui,
    shown: usize,
    context: &PageContext<'_>,
    pairs: &[MergePair],
) -> Option<usize> {
    let ctx = ui.ctx().clone();
    let name = i18n::text(&ctx, "home-merges-files");
    let labels: Vec<String> = pairs
        .iter()
        .map(|pair| entry_label(&ctx, context, &pair.copy))
        .collect();

    let options: Vec<_> = labels.iter().map(|label| (label.as_str(), None)).collect();

    // It keeps the focus as it moves between a scrolled and a plain parent.
    let place = UiBuilder::new().scope_id(Id::unique("toolbox_gui::home::merges::picker"));
    ui.scope_builder(place, |ui| {
        Select::new(&name, &options)
            .selected(Some(shown))
            .width(ui.available_width())
            .show(ui)
            .value
    })
    .inner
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
                let label = entry_label(&ctx, context, &pair.copy);
                let icon = if queued(context.changes, &pair.copy).is_some() {
                    icons::VIEW_PIM_TASKS
                } else {
                    icons::VCS_DIFF
                };

                if nav_row(ui, icon, &label, index == dialog.shown, look).clicked() {
                    dialog.shown = index;
                }
            }
        },
    );
}

fn entry_label(ctx: &Context, context: &PageContext<'_>, copy: &MergeCopy) -> String {
    let name = copy.original().as_str();

    if queued(context.changes, copy).is_some() {
        i18n::text_with(ctx, "home-merges-queued-file", &[("file", Arg::from(name))]).into_owned()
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

/// Cancel, or Done once a merge waits, closes the dialog and keeps the
/// queued changes, as the title's close does.
pub(super) fn cancel() -> Pending<()> {
    Pending::new(Id::unique("toolbox_gui::home::merges::cancel"))
}
