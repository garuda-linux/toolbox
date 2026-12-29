pub mod actions;
pub mod more;
mod picture;
#[cfg(test)]
mod tests;

use std::borrow::Cow;

use egui::{Response, Ui};
use fluent_templates::LanguageIdentifier;
pub use picture::{
    Initial, found_picture, package_picture, picture_height, picture_or_initial, picture_slot,
};
use toolbox_gui_kit::UiExt as _;
use toolbox_gui_kit::fonts::{self, BODY, Weight};
use toolbox_gui_kit::icons::{self, Icon};
use toolbox_gui_kit::tokens::{self, Tokens};
use toolbox_gui_kit::widgets::{
    RowState, Select, Tone, banner, card, empty_state_action, no_banner, row_height, section_intro,
    skeleton_rows, switch, text_block_height,
};

use super::PageContext;
use super::setting_row::Switch;
use crate::command::AppCommand;
use crate::i18n;
use crate::i18n::Arg;
use crate::page::PageId;
use crate::refused::Shown;
use crate::snapshot::SnapshotRead;

pub const MENU_AND_SWITCH: f32 = 90.0;
pub const SWITCH_WIDTH: f32 = 40.0;
/// An app picture's edge in pixels, as the icon theme is asked for it.
pub const PICTURE_PIXELS: u16 = 32;
pub const PICTURE_SIZE: f32 = 32.0;
pub const PICTURE_RADIUS: u8 = 6;

/// What a cached row text depends on besides its page's inputs: the
/// language, the colours and the size of the text.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    language: LanguageIdentifier,
    tokens: std::sync::Arc<Tokens>,
    body: egui::FontId,
}

impl Look {
    pub fn of(ui: &Ui) -> Self {
        Self {
            language: i18n::language(ui.ctx()),
            tokens: tokens::current(ui.ctx()),
            body: fonts::font(ui.style(), Weight::Regular, BODY),
        }
    }
}

/// What screen readers call the button `action` of the row `row`, where
/// every row has a button of the same text.
pub fn action_name(ctx: &egui::Context, action: &str, row: &str) -> String {
    let args = [("action", Arg::from(action)), ("row", Arg::from(row))];
    i18n::text_with(ctx, "common-action-in-row", &args).into_owned()
}

/// [`action_name`] for a button that installs, removes or takes back.
pub fn package_action_name(ctx: &egui::Context, action: &str, name: &str) -> String {
    let args = [("action", Arg::from(action)), ("name", Arg::from(name))];
    i18n::text_with(ctx, "packages-action-name", &args).into_owned()
}

pub fn sort_select<T>(ui: &mut Ui, label_id: &str, orders: &[(T, &str)], order: &mut T)
where
    T: Copy + PartialEq,
{
    sort_select_on_tab(ui, label_id, orders, &[], order);
}

/// A [`sort_select`] on one of a page's tabs, with room for the texts `beside`
/// of the other tab.
///
/// Without it the toolbar would fit beside the title on one tab only, and
/// the header would change its height with the tab.
pub fn sort_select_on_tab<T>(
    ui: &mut Ui,
    label_id: &str,
    orders: &[(T, &str)],
    beside: &[&str],
    order: &mut T,
) where
    T: Copy + PartialEq,
{
    let ctx = ui.ctx().clone();
    let names: Vec<Cow<'static, str>> = orders.iter().map(|(_, id)| i18n::text(&ctx, id)).collect();

    let shown: Vec<_> = names.iter().map(|name| (&**name, None)).collect();
    let current = orders.iter().position(|(each, _)| each == order);
    let label = i18n::text(&ctx, label_id);
    let sort_by = i18n::text(&ctx, "common-sort-by");
    let beside: Vec<_> = beside.iter().map(|id| i18n::text(&ctx, id)).collect();
    let width = Select::fitting_width(ui, names.iter().chain(&beside).map(|name| &**name));
    let picked = Select::new(&label, &shown)
        .caption(&sort_by)
        .selected(current)
        .width(width)
        .show(ui);

    if let Some((picked, _)) = picked.value.and_then(|index| orders.get(index)) {
        *order = *picked;
    }
}

/// A section's heading with what the section holds under it, in sight
/// rather than behind a button.
pub fn intro(ui: &mut Ui, title_id: &str, detail_id: &str) {
    let ctx = ui.ctx().clone();
    section_intro(
        ui,
        &i18n::text(&ctx, title_id),
        &i18n::text(&ctx, detail_id),
    );
}

/// The switch at a list row's edge, disabled while the list waits for
/// a plan. Returns whether it flipped, by a click or by Space on the focused row.
pub fn row_switch(ui: &mut Ui, state: &RowState, toggle: Switch, name: &str) -> bool {
    let Switch { on, enabled } = toggle;
    let enabled = enabled && ui.is_enabled();
    let clicked = ui
        .enabled_ui(enabled, |ui| switch(ui, on, name).clicked())
        .inner;

    clicked || (state.toggle && enabled)
}

pub fn refusal_banner(ui: &mut Ui, tone: Tone, text: &str) -> bool {
    let dismiss = i18n::text(ui.ctx(), "common-dismiss");
    let dismissed = banner(ui, tone, text, &[&dismiss]).value == Some(0);
    ui.add_space(ui.tokens().sizes.card_gap);
    dismissed
}

/// A banner for a read that is partly unread, with Read again when `again`
/// is set. Returns whether Read again was pressed.
pub fn read_again_banner(ui: &mut Ui, tone: Tone, text: &str, again: bool) -> bool {
    let label = i18n::text(ui.ctx(), "common-read-again");
    let action = again.then_some(&*label);
    banner(ui, tone, text, action.as_slice()).value == Some(0)
}

/// In place of a list that could not be read, with Read again under
/// `detail`. Returns whether Read again was pressed.
pub fn read_again_state(ui: &mut Ui, icon: Icon, title: &str, detail: &str) -> bool {
    let again = i18n::text(ui.ctx(), "common-read-again");
    empty_state_action(ui, icon, title, detail, &again).clicked()
}

/// Placeholder rows of one line each, named by `id`.
pub fn reading_lines(ui: &mut Ui, rows: usize, id: &str) -> Response {
    let name = i18n::text(ui.ctx(), id);
    let height = row_height(ui, text_block_height(ui, 1));
    card(ui, |ui| skeleton_rows(ui, rows, height, &name)).inner
}

/// The banner of a page's refused click. Its dismiss sends
/// `DismissRefusal` for `page`, which clears the refusal.
///
/// Call it also without a refusal, for [`no_banner`].
pub fn refused_page_banner(
    ui: &mut Ui,
    context: &PageContext<'_>,
    refused: Option<&impl Shown>,
    tone: Tone,
    page: PageId,
) {
    let Some(refused) = refused else {
        no_banner(ui);
        return;
    };

    if refusal_banner(ui, tone, &refused.text(ui.ctx())) {
        context.commands.send(AppCommand::DismissRefusal(page));
    }
}

/// Dismisses what was refused on the tab of `page` the user just left.
pub fn drop_refusal(context: &PageContext<'_>, refused: Option<&impl Shown>, page: PageId) {
    if refused.is_some() {
        context.commands.send(AppCommand::DismissRefusal(page));
    }
}

/// Above rows that show while the first read of the system failed: the
/// failure with Read again.
pub fn first_read_failed_banner(ui: &mut Ui, context: &PageContext<'_>) {
    if context.snapshot_read != SnapshotRead::FirstFailed {
        no_banner(ui);
        return;
    }

    let text = i18n::text(ui.ctx(), "status-read-failed");
    if read_again_banner(ui, Tone::Warning, &text, true) {
        context.commands.send(AppCommand::ReadSystem);
    }

    ui.add_space(ui.tokens().sizes.card_gap);
}

/// In place of a page's placeholder rows while the first read of the
/// system failed, as no read comes by itself then: the failure with Read
/// again. Returns whether it showed.
pub fn first_read_failed(ui: &mut Ui, context: &PageContext<'_>) -> bool {
    if context.snapshot_read != SnapshotRead::FirstFailed {
        return false;
    }

    let title = i18n::text(ui.ctx(), "status-read-failed");
    if read_again_state(ui, icons::ERROR, &title, "") {
        context.commands.send(AppCommand::ReadSystem);
    }

    true
}
