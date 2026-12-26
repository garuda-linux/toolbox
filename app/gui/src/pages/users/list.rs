use egui::Ui;
use toolbox_core::features::users::listing::UserOrder;
use toolbox_core::features::users::rows::UserRow;
use toolbox_core::features::users::view::{self, Shown};
use toolbox_gui_kit::fonts::{SMALL, Weight};
use toolbox_gui_kit::row_cache::{RowCache, Same};
use toolbox_gui_kit::widgets::{
    ButtonKind, ListItem, RowList, empty_state_action, pill_button, rich, toggle_chips,
};
use toolbox_gui_kit::{UiExt as _, icons};
use toolbox_state::Snapshot;

use super::dialogs::Dialog;
use super::{accounts_ready, row};
use crate::i18n;
use crate::i18n::Arg;
use crate::pages::PageContext;
use crate::pages::rows::sort_select_on_tab;
use crate::pages::search_empty::{echoed, hidden_matches_state, search_empty_state};

pub(super) const ORDERS: [(UserOrder, &str); 5] = [
    (UserOrder::Name, "users-order-name"),
    (UserOrder::Id, "users-order-id"),
    (UserOrder::FullName, "users-order-full-name"),
    (UserOrder::Home, "users-order-home"),
    (UserOrder::Shell, "users-order-shell"),
];

/// A row as the list shows it, named for screen readers by its user and
/// full name.
#[derive(Debug)]
pub struct Item {
    row: UserRow,
    name: String,
}

impl From<UserRow> for Item {
    fn from(row: UserRow) -> Self {
        let name = match row.shown_full_name() {
            "" => row.user.name.to_string(),
            full_name => format!("{}, {full_name}", row.user.name),
        };

        Self { row, name }
    }
}

impl ListItem for Item {
    fn key(&self) -> &str {
        self.row.user.name.as_str()
    }

    fn name(&self) -> &str {
        &self.name
    }

    fn acts(&self) -> bool {
        false
    }
}

/// What the search and the filter keep of the accounts.
#[derive(Debug)]
pub struct Listed {
    rows: Vec<Item>,
    /// How many accounts the search finds that the filter hides, while it
    /// hides every one.
    hidden: usize,
}

/// Keyed by the filter and the order besides the search, the system and
/// the queue.
pub type Rows = RowCache<(bool, UserOrder, Same<Snapshot>, u64), Listed>;

pub fn show(
    ui: &mut Ui,
    context: &PageContext<'_>,
    (shown, cache): (&mut Shown, &mut Rows),
    dialog: &mut Option<Dialog>,
) {
    let ctx = ui.ctx().clone();
    let text = |id: &str| i18n::text(&ctx, id);
    let known = view::accounts_known(context.snapshot);
    toolbar(ui, context, shown, dialog, known);
    let ids = ("users-reading", "users-unavailable");
    if !accounts_ready(ui, context, ids, row::height(ui)) {
        return;
    }

    let rest = (
        shown.regular_only,
        shown.user_order,
        Same::of(context.snapshot),
        context.revision,
    );

    let listed = cache.get(&[&shown.user_search], rest, || list(context, shown));

    let counts = [
        ("shown", Arg::from(listed.rows.len())),
        ("count", Arg::from(view::users_total(context.snapshot))),
    ];

    small(ui, &i18n::text_with(&ctx, "users-count", &counts));
    ui.add_space(ui.tokens().sizes.card_gap);
    if listed.rows.is_empty() {
        nobody(ui, shown, listed.hidden);
        return;
    }

    let name = text("users-list");
    let heights = row::heights(ui);
    let mut focused = false;
    RowList::new("users-list", &name, heights).show(
        ui,
        listed.rows.as_slice(),
        |ui, item, state| {
            focused |= state.response.has_focus();
            row::show(ui, context, (&item.row, state), dialog);
        },
    );

    // Only keyboard use needs the keys, and a mouse visit would read the
    // same sentence every time.
    if !focused {
        return;
    }

    ui.add_space(ui.tokens().sizes.card_gap);
    small(ui, &text("users-keys"));
}

fn small(ui: &mut Ui, text: &str) {
    let secondary = ui.tokens().secondary;
    ui.label(rich(ui, text, Weight::Plain, SMALL, secondary));
}

fn list(context: &PageContext<'_>, shown: &Shown) -> Listed {
    let _build = tracing::trace_span!("build rows").entered();
    let rows: Vec<_> = view::users(context.snapshot, context.changes, shown)
        .into_iter()
        .map(Item::from)
        .collect();

    // Only the empty state needs the count.
    let hidden = if rows.is_empty() {
        view::users_found(context.snapshot, context.changes, &shown.user_search)
    } else {
        0
    };

    Listed { rows, hidden }
}

fn toolbar(
    ui: &mut Ui,
    context: &PageContext<'_>,
    shown: &mut Shown,
    dialog: &mut Option<Dialog>,
    known: bool,
) {
    let ctx = ui.ctx().clone();
    let text = |id: &str| i18n::text(&ctx, id);
    ui.horizontal(|ui| {
        let add = ui
            .enabled_ui(known && !context.busy, |ui| {
                pill_button(ui, &text("users-add"), ButtonKind::Primary)
            })
            .inner;

        if add.clicked() {
            *dialog = Some(Dialog::AddUser(Box::default()));
        }

        ui.add_space(ui.tokens().sizes.card_gap);
        let label = text("users-regular-only");
        let on = shown.regular_only;
        let flipped = toggle_chips(ui, "users-filters", &[((), &*label)], |()| on);
        flipped
            .response
            .on_hover_text(text("users-regular-only-detail"));
        if flipped.value.is_some() {
            shown.regular_only = !on;
        }
    });

    ui.add_space(ui.tokens().sizes.card_gap);
}

fn nobody(ui: &mut Ui, shown: &mut Shown, hidden: usize) {
    let ctx = ui.ctx().clone();
    let text = |id: &str| i18n::text(&ctx, id);
    if shown.user_search.is_empty() {
        let detail = text("users-none-regular-detail");
        let show_all = text("users-show-all");
        let title = text("users-none-regular");
        if empty_state_action(ui, icons::USER_OTHERS, &title, &detail, &show_all).clicked() {
            shown.regular_only = false;
        }

        return;
    }
    if hidden > 0 {
        let chip = text("users-regular-only");
        let echo = echoed(shown.user_search.trim());
        let named = [("filter", Arg::from(&*chip)), ("search", Arg::from(&echo))];
        let title = i18n::text_with(&ctx, "users-nothing-in-filter", &named);
        let detail = text("users-nothing-in-filter-detail");
        if hidden_matches_state(ui, (&title, &detail), hidden) {
            shown.regular_only = false;
        }

        return;
    }

    if search_empty_state(ui, &shown.user_search, &text("users-search-detail")) {
        shown.user_search.clear();
    }
}

pub fn sort(ui: &mut Ui, shown: &mut Shown) {
    let beside = super::groups::ORDERS.map(|(_, text)| text);
    sort_select_on_tab(ui, "users-sort", (&ORDERS, &beside), &mut shown.user_order);
}
