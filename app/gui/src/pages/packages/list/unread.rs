//! What the list shows while the index or the updates are read, and
//! when they could not be.

use egui::Ui;
use toolbox_gui_kit::icons;
use toolbox_gui_kit::widgets::{SkeletonRows, Tone, card, skeleton_list};

use super::super::row;
use crate::command::PackagesCommand;
use crate::i18n;
use crate::i18n::Arg;
use crate::packages::Packages;
use crate::pages::PageContext;
use crate::pages::rows::{read_again_banner, read_again_state};
use crate::read::Read;

/// Placeholder rows while the list comes, enough to fill a window.
const SKELETON_ROWS: usize = 6;

pub(super) fn placeholder(ui: &mut Ui, id: &str, compact: bool) {
    let name = i18n::text(ui.ctx(), id);
    let rows = SkeletonRows {
        count: SKELETON_ROWS,
        row_height: row::height(ui, compact),
        leading: true,
    };

    card(ui, |ui| skeleton_list(ui, rows, &name));
}

fn index_text(context: &PageContext<'_>) -> &'static str {
    if matches!(context.service::<Packages>().index(), Read::Unavailable) {
        "packages-unavailable"
    } else {
        "packages-failed"
    }
}

/// Nothing else shows without the index, so its failure fills the page.
pub(super) fn unreadable_page(ui: &mut Ui, context: &PageContext<'_>) {
    let said = i18n::text(ui.ctx(), index_text(context));
    if read_again_state(ui, icons::ERROR, &said, "") {
        context.commands.send(PackagesCommand::Refresh);
    }
}

pub(super) fn unreadable_index(ui: &mut Ui, context: &PageContext<'_>) {
    unreadable(ui, context, index_text(context));
}

/// The list lacks the packages of the repositories `names` lists.
pub(super) fn unread_repositories(ui: &mut Ui, context: &PageContext<'_>, names: &str) {
    let text = i18n::text_with(
        ui.ctx(),
        "packages-repositories-unread",
        &[("names", Arg::from(names))],
    );

    warned(ui, context, &text);
}

pub fn unreadable(ui: &mut Ui, context: &PageContext<'_>, id: &str) {
    let text = i18n::text(ui.ctx(), id);
    warned(ui, context, &text);
}

fn warned(ui: &mut Ui, context: &PageContext<'_>, text: &str) {
    if read_again_banner(ui, Tone::Warning, text, true) {
        context.commands.send(PackagesCommand::Refresh);
    }
}
