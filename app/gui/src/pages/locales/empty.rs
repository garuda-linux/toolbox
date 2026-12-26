//! What a tab shows when the search or the chips leave its list empty.

use egui::Ui;
use toolbox_core::features::locales::Filter;
use toolbox_gui_kit::icons;
use toolbox_gui_kit::widgets::{empty_state, empty_state_action};

use crate::i18n;
use crate::i18n::Arg;
use crate::pages::Titled;
use crate::pages::search_empty::{echoed, hidden_matches_state};

/// The Locales tab without a row, while `found` locales match the search
/// with both chips off.
pub fn locales(ui: &mut Ui, filter: &mut Filter, found: usize) {
    if found == 0 {
        nothing(
            ui,
            Titled {
                title: "locales-none",
                detail: "locales-none-detail",
            },
            filter,
        );
        return;
    }

    let ctx = ui.ctx().clone();
    let utf8 = i18n::text(&ctx, "locales-filter-utf8");
    let enabled = i18n::text(&ctx, "locales-filter-enabled");
    let chips = match (filter.utf8_only, filter.enabled_only) {
        (true, true) => {
            let both = [
                ("first", Arg::from(&*utf8)),
                ("second", Arg::from(&*enabled)),
            ];

            i18n::text_with(&ctx, "locales-filter-both", &both)
        }
        (_, false) => utf8,
        (false, true) => enabled,
    };

    let search = filter.search.trim();
    let echo = echoed(search);
    let named = [("filter", Arg::from(&*chips)), ("search", Arg::from(&echo))];
    let detail = i18n::text(&ctx, "locales-none-in-filter-detail");
    let show_all = if search.is_empty() {
        let title = i18n::text_with(&ctx, "locales-none-in-filter", &named);
        let all = i18n::text(&ctx, "locales-show-all");
        empty_state_action(ui, icons::SYSTEM_SEARCH, &title, &detail, &all).clicked()
    } else {
        let title = i18n::text_with(&ctx, "locales-no-match-in-filter", &named);
        hidden_matches_state(
            ui,
            Titled {
                title: &title,
                detail: &detail,
            },
            found,
        )
    };

    if show_all {
        filter.utf8_only = false;
        filter.enabled_only = false;
    }
}

/// `id` above `detail_id`, with Clear Search under it while there is a
/// search to clear.
pub fn nothing(
    ui: &mut Ui,
    Titled {
        title: id,
        detail: detail_id,
    }: Titled<'_>,
    filter: &mut Filter,
) {
    let ctx = ui.ctx().clone();
    let title = i18n::text(&ctx, id);
    let detail = i18n::text(&ctx, detail_id);
    if filter.search.is_empty() {
        _ = empty_state(ui, icons::SYSTEM_SEARCH, &title, &detail);
        return;
    }

    let clear = i18n::text(&ctx, "search-clear");
    if empty_state_action(ui, icons::SYSTEM_SEARCH, &title, &detail, &clear).clicked() {
        filter.search.clear();
    }
}
