mod row;
mod unload;

use std::borrow::Cow;
use std::sync::Arc;

use egui::{Align, Galley, Layout, Ui, vec2};
use toolbox_core::features::network::{DriverFilter, DriverRow, DriverState, driver_rows, visible};
use toolbox_gui_kit::fonts::{SMALL, Weight};
use toolbox_gui_kit::row_cache::{RowCache, Same};
use toolbox_gui_kit::widgets::{
    ListItem, RowHeights, RowList, card, empty_state, empty_state_action, line, named_chips,
    push_height, rich, skeleton_rows, split_row_height, text_block_height_with,
};
use toolbox_gui_kit::{UiExt as _, icons, tokens};
use toolbox_state::network::drivers::{Category, ModuleFacts};
pub(super) use unload::forget;

use crate::i18n;
use crate::i18n::Arg;
use crate::pages::PageContext;
use crate::pages::rows::first_read_failed;

const CONTROLS_WIDTH: f32 = tokens::Sizes::DEFAULT.row_actions_narrow;
const SKELETON_ROWS: usize = 6;

const STATES: [Option<DriverState>; 4] = [
    None,
    Some(DriverState::Loaded),
    Some(DriverState::Blacklisted),
    Some(DriverState::Available),
];

const KINDS: [Option<Category>; 4] = [
    None,
    Some(Category::Ethernet),
    Some(Category::Wireless),
    Some(Category::Other),
];

#[derive(Debug)]
struct Item(DriverRow);

impl ListItem for Item {
    fn key(&self) -> &str {
        self.0.name.as_str()
    }

    fn name(&self) -> &str {
        self.0.name.as_str()
    }

    fn acts(&self) -> bool {
        false
    }
}

/// The drivers the filter lets through, out of how many there are.
#[derive(Debug)]
pub struct Drivers {
    total: usize,
    shown: Vec<Item>,
}

/// `None` while the snapshot holds no drivers. Keyed by the filter's
/// state and kind besides its search, the system and the queue.
pub type Rows = RowCache<
    (
        Option<DriverState>,
        Option<Category>,
        Same<toolbox_state::Snapshot>,
        u64,
    ),
    Option<Drivers>,
>;

pub fn show(ui: &mut Ui, context: &PageContext<'_>, filter: &mut DriverFilter, rows: &mut Rows) {
    unload::question(ui.ctx(), context);
    if !listed(ui, context, Option::as_ref(&drivers(context, filter, rows))) {
        return;
    }

    let ctx = ui.ctx().clone();
    let text = |id: &str| i18n::text(&ctx, id);
    filters(ui, filter);

    // A chip picked just now applies in this frame already.
    let drivers = drivers(context, filter, rows);
    let Some(Drivers { total, shown }) = drivers.as_ref() else {
        return;
    };

    let count = i18n::text_with(
        &ctx,
        "network-drivers-count",
        &[
            ("shown", Arg::from(shown.len())),
            ("count", Arg::from(total)),
        ],
    );

    ui.label(rich(
        ui,
        &count,
        Weight::Plain,
        SMALL,
        ui.tokens().secondary,
    ));
    ui.add_space(ui.tokens().sizes.card_gap);

    if shown.is_empty() {
        let title = text("network-drivers-no-match");
        let clear = text("network-drivers-clear");
        if empty_state_action(ui, icons::SYSTEM_SEARCH, &title, "", &clear).clicked() {
            filter.search.clear();
            filter.state = None;
            filter.category = None;
        }

        return;
    }

    let name = text("network-drivers-list");
    let height = RowHeights::Fixed(height(ui));
    RowList::new("network-drivers", &name, height).show(ui, shown.as_slice(), |ui, item, state| {
        row::show(ui, context, (&item.0, state));
    });
}

fn height(ui: &Ui) -> f32 {
    let button = push_height(ui);
    let words = text_block_height_with(ui, 1, button);
    split_row_height(ui, words, vec2(CONTROLS_WIDTH, button))
}

/// The drivers `filter` lets through, from the cache while nothing they
/// come from changed.
fn drivers(
    context: &PageContext<'_>,
    filter: &DriverFilter,
    rows: &mut Rows,
) -> Arc<Option<Drivers>> {
    let rest = (
        filter.state,
        filter.category,
        Same::of(context.snapshot),
        context.revision,
    );

    rows.get(&[&filter.search], rest, || {
        let _build = tracing::trace_span!("build rows").entered();
        let facts = context.snapshot.part::<ModuleFacts>()?;
        let all = driver_rows(facts, context.changes);
        let shown = visible(&all, filter)
            .into_iter()
            .cloned()
            .map(Item)
            .collect();

        Some(Drivers {
            total: all.len(),
            shown,
        })
    })
}

/// Whether there are drivers, else the rows to come or the empty state that
/// says why not.
fn listed(ui: &mut Ui, context: &PageContext<'_>, drivers: Option<&Drivers>) -> bool {
    let ctx = ui.ctx().clone();
    let text = |id: &str| i18n::text(&ctx, id);
    if !context.probed {
        if !first_read_failed(ui, context) {
            let name = text("network-drivers-reading");
            let height = height(ui);
            card(ui, |ui| skeleton_rows(ui, SKELETON_ROWS, height, &name));
        }

        return false;
    }

    let (title, detail) = match drivers {
        None => ("network-drivers-unreadable", None),
        Some(found) if found.total == 0 => {
            ("network-drivers-none", Some("network-drivers-none-detail"))
        }
        Some(_) => return true,
    };

    empty_state(
        ui,
        icons::HELP_ABOUT,
        &text(title),
        &detail.map(text).unwrap_or_default(),
    );
    false
}

fn filters(ui: &mut Ui, filter: &mut DriverFilter) {
    let states = STATES.map(|state| state.map_or("network-drivers-all", state_id));
    let kinds = KINDS.map(|kind| kind.map_or("network-drivers-all", kind_id));
    let names =
        ["network-drivers-state", "network-drivers-kind"].map(|id| i18n::text(ui.ctx(), id));

    // Both names take one column, so the two chip rows start at one x.
    let column = names
        .iter()
        .map(|name| caption(ui, name).size().x)
        .fold(0.0_f32, f32::max);

    pick(
        ui,
        (&names[0], column),
        (&STATES, &states),
        &mut filter.state,
    );
    ui.add_space(ui.tokens().sizes.control_gap);
    pick(
        ui,
        (&names[1], column),
        (&KINDS, &kinds),
        &mut filter.category,
    );
    ui.add_space(ui.tokens().sizes.card_gap);
}

fn caption(ui: &Ui, name: &str) -> Arc<Galley> {
    line(ui, name, Weight::Medium, SMALL, ui.tokens().secondary)
}

/// One chip row behind its visible name, `column` wide. The group keeps the
/// name too, so each row's "All" tells which row it belongs to.
fn pick<T>(
    ui: &mut Ui,
    (name, column): (&str, f32),
    (values, ids): (&[T], &[&str]),
    current: &mut T,
) where
    T: Copy + PartialEq,
{
    let ctx = ui.ctx().clone();
    let names: Vec<Cow<'static, str>> = ids.iter().map(|id| i18n::text(&ctx, id)).collect();

    let options: Vec<(T, &str)> = values
        .iter()
        .copied()
        .zip(names.iter().map(AsRef::as_ref))
        .collect();

    ui.horizontal(|ui| {
        let height = caption(ui, name).size().y;
        let layout = Layout::left_to_right(Align::Center);
        ui.allocate_ui_with_layout(vec2(column, height), layout, |ui| {
            ui.set_min_width(column);
            ui.label(rich(ui, name, Weight::Medium, SMALL, ui.tokens().secondary));
        });
        ui.add_space(ui.tokens().sizes.control_gap);

        if let Some(picked) = named_chips(ui, name, &options, *current).value {
            *current = picked;
        }
    });
}

const fn state_id(state: DriverState) -> &'static str {
    match state {
        DriverState::Loaded => "network-driver-loaded",
        DriverState::Blacklisted => "network-driver-blacklisted",
        DriverState::Available => "network-driver-available",
    }
}

const fn kind_id(kind: Category) -> &'static str {
    match kind {
        Category::Ethernet => "network-kind-ethernet",
        Category::Wireless => "network-kind-wireless",
        Category::Other => "network-kind-other",
    }
}
