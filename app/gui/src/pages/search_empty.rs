//! The empty state of a list that the search emptied. Every page says the
//! same title and offers the same Clear search button, so only the detail
//! names what the page searches.

use std::borrow::Cow;

use egui::Ui;
use toolbox_gui_kit::icons;
use toolbox_gui_kit::widgets::empty_state_action;

use crate::i18n;
use crate::i18n::Arg;
use crate::pages::Titled;

/// How much of a search an empty state repeats. The field shows the rest.
const ECHO_CHARS: usize = 40;

/// Returns whether Clear search was pressed, the caller empties its search.
pub fn search_empty_state(ui: &mut Ui, search: &str, detail: &str) -> bool {
    let ctx = ui.ctx().clone();
    let title = i18n::text_with(
        &ctx,
        "search-nothing-matches",
        &[("search", Arg::from(&echoed(search)))],
    );

    let clear = i18n::text(&ctx, "search-clear");

    empty_state_action(ui, icons::SYSTEM_SEARCH, &title, detail, &clear).clicked()
}

/// `search` as a text about it repeats it, so a long paste does not push the
/// buttons under it out of sight.
pub fn echoed(search: &str) -> Cow<'_, str> {
    let cut = search.char_indices().nth(ECHO_CHARS);
    cut.and_then(|(end, _)| search.get(..end))
        .map_or(Cow::Borrowed(search), |start| {
            Cow::Owned(format!("{start}…"))
        })
}

/// The empty state of a list whose picked chips hide all `matches` of its
/// search. `title` and `detail` name the chips.
///
/// Returns whether the button that shows them was pressed, the caller turns
/// its chips off.
pub fn hidden_matches_state(
    ui: &mut Ui,
    Titled { title, detail }: Titled<'_>,
    matches: usize,
) -> bool {
    let count = [("count", Arg::from(matches))];
    let all = i18n::text_with(ui.ctx(), "search-show-all-matches", &count);
    empty_state_action(ui, icons::SYSTEM_SEARCH, title, detail, &all).clicked()
}
