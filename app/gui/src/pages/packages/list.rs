mod chips;
mod unread;

use std::collections::BTreeSet;
use std::sync::Arc;

use chips::{AurChip, ChipCounts, filters, idle_filters};
use egui::Ui;
use toolbox_core::features::packages::list::{Catalog, Filter, View};
use toolbox_gui_kit::row_cache::Same;
use toolbox_gui_kit::widgets::{
    ListItem, RowHeights, RowList, Rows, dimmed, empty_state, empty_state_action, no_banner,
    page_toolbar,
};
use toolbox_gui_kit::{UiExt as _, icons};
use toolbox_plan::PackageName;
use toolbox_services::home::Updates;
pub use unread::unreadable;
use unread::{placeholder, unread_repositories, unreadable_index, unreadable_page};

use super::row::{self, PackageRow, Row};
use super::{PackagesPage, Side, aur};
use crate::command::PackagesCommand;
use crate::i18n;
use crate::i18n::Arg;
use crate::packages::Packages;
use crate::pages::header::{refresh_header_reading, search};
use crate::pages::search_empty::{echoed, hidden_matches_state, search_empty_state};
use crate::pages::{PageContext, Titled};
use crate::read::Read;

/// The rows of `places` in `entries`, each built only when the list draws
/// it: the AUR alone has about a hundred thousand.
pub struct Picked<'a, E, F> {
    pub places: &'a [usize],
    pub entries: &'a [E],
    pub row: F,
}

impl<'a, E, I, F> Rows for Picked<'a, E, F>
where
    I: ListItem,
    F: Fn(&'a E) -> I,
{
    type Item<'b>
        = I
    where
        Self: 'b;

    fn len(&self) -> usize {
        self.places.len()
    }

    fn get(&self, index: usize) -> Option<I> {
        let place = *self.places.get(index)?;
        self.entries.get(place).map(&self.row)
    }
}

pub fn header(page: &mut PackagesPage, ui: &mut Ui, context: &PageContext<'_>) {
    let packages = context.service::<Packages>();
    let reading = packages.reading();
    let index = packages.index();
    let searchable = !matches!(index, Read::Unavailable | Read::Failed)
        || (context.shows_aur() && matches!(packages.aur(), Read::Known(_)));

    if refresh_header_reading(
        ui,
        Titled {
            title: "page-packages",
            detail: "page-packages-subtitle",
        },
        reading,
        |ui| {
            // Open while the list is read, so what is typed right after the
            // page opens narrows it once it is there.
            page_toolbar(
                ui,
                page,
                |page, ui| {
                    ui.enabled_ui(searchable, |ui| {
                        _ = search(ui, &mut page.search, "packages-search", "packages-search");
                    });
                },
                |_, _| {},
            );
        },
    ) {
        context.commands.send(PackagesCommand::Refresh);
    }
}

/// The list's top, which spans the page above both columns: the chips, the
/// AUR's lines and the notice of a repository index that cannot be read.
pub fn top(page: &mut PackagesPage, ui: &mut Ui, context: &PageContext<'_>) {
    let aur_on = context.shows_aur();
    if !aur_on && page.filter == Filter::Aur {
        page.filter = Filter::default();
    }

    match context.service::<Packages>().index() {
        Read::Known(catalog) => {
            let catalog = Arc::clone(catalog);
            if let Some(names) = catalog.unread().named() {
                unread_repositories(ui, context, &names);
                ui.add_space(ui.tokens().sizes.header_gap);
            } else {
                no_banner(ui);
            }

            known_top(page, ui, context, &catalog, false);
        }
        Read::NotAsked | Read::Loading => {
            ui.enabled_ui(false, |ui| idle_filters(page, ui, aur_on));
        }
        Read::Unavailable | Read::Failed if !aur_on => idle_filters(page, ui, aur_on),
        Read::Unavailable | Read::Failed => {
            // Only the AUR's chip has rows without pacman's databases.
            page.filter = Filter::Aur;
            unreadable_index(ui, context);
            ui.add_space(ui.tokens().sizes.header_gap);
            let catalog = Arc::clone(&page.unread_index);
            known_top(page, ui, context, &catalog, true);
        }
    }
}

/// The list's column under the top: the rows, or the state that stands in
/// for them while the index is read or cannot be.
pub fn column(page: &mut PackagesPage, ui: &mut Ui, context: &PageContext<'_>) {
    let aur_on = context.shows_aur();
    match context.service::<Packages>().index() {
        Read::Known(catalog) => {
            let catalog = Arc::clone(catalog);
            known_column(page, ui, context, &catalog, aur_on);
        }
        Read::NotAsked | Read::Loading => placeholder(ui, "packages-loading", page.open.is_some()),
        Read::Unavailable | Read::Failed if !aur_on => unreadable_page(ui, context),
        Read::Unavailable | Read::Failed => {
            let catalog = Arc::clone(&page.unread_index);
            known_column(page, ui, context, &catalog, aur_on);
        }
    }
}

/// The chips and the AUR's lines of a read index. `unread` leaves the
/// repository chips off, as the AUR alone lists then.
fn known_top(
    page: &mut PackagesPage,
    ui: &mut Ui,
    context: &PageContext<'_>,
    catalog: &Arc<Catalog>,
    unread: bool,
) {
    let aur_on = context.shows_aur();
    let updates = Updates::of(context.home.status_read());
    let view = view_of(page, catalog, &updates, context);
    let aur_rows = aur_on.then(|| aur::rows_of(page, context)).flatten();
    let counts = ChipCounts {
        repository: (!unread).then_some(view.counts),
        updates_known: updates.is_known(),
        aur: match &aur_rows {
            Some(rows) => AurChip::Counted(rows.len()),
            None if aur_on => AurChip::Reading,
            None => AurChip::Off,
        },
    };

    filters(page, ui, counts);
    match (aur_on, page.filter) {
        (false, _) => aur::off_hint(ui, context),
        (true, Filter::Aur) => aur::note(ui, context),
        (true, _) => {}
    }
}

/// The rows of a read index, or the AUR's list or the updates' state the
/// chip picked.
fn known_column(
    page: &mut PackagesPage,
    ui: &mut Ui,
    context: &PageContext<'_>,
    catalog: &Arc<Catalog>,
    aur_on: bool,
) {
    if page.filter == Filter::Aur {
        let aur_rows = aur_on.then(|| aur::rows_of(page, context)).flatten();
        let places = aur_rows.as_ref().map(|rows| rows.as_slice());
        aur::body(page, ui, context, catalog, places);
        return;
    }

    let updates = Updates::of(context.home.status_read());
    if page.filter == Filter::Updates && !updates_read(ui, context, &updates, page.open.is_some()) {
        return;
    }

    let view = view_of(page, catalog, &updates, context);
    if view.rows.is_empty() {
        if view.counts.all > 0 && !page.search.trim().is_empty() {
            hidden_matches(page, ui, view.counts.all);
        } else if let matches @ 1.. = aur_matches(page, context) {
            in_aur(page, ui, matches);
        } else {
            nothing(page, ui);
        }

        return;
    }

    rows(page, ui, context, catalog, &view.rows);
}

/// The view of the repositories' catalog under the chip and the search.
fn view_of(
    page: &mut PackagesPage,
    catalog: &Arc<Catalog>,
    updates: &Updates,
    context: &PageContext<'_>,
) -> Arc<View> {
    let key = (page.filter, Same::of(catalog), context.home.status_revision);
    page.view.get(&[&page.search], key, || {
        let _build = tracing::trace_span!("filter packages").entered();
        let none = BTreeSet::new();
        let pending = match updates {
            Updates::Known(pending) => pending,
            Updates::Unread | Updates::Failed => &none,
        };

        catalog.view(page.filter, &page.search, pending)
    })
}

fn rows(
    page: &mut PackagesPage,
    ui: &mut Ui,
    context: &PageContext<'_>,
    catalog: &Catalog,
    places: &[usize],
) {
    let shown = Picked {
        places,
        entries: catalog.entries(),
        row: |entry| Row { entry, catalog },
    };

    let list = i18n::text(ui.ctx(), "page-packages");
    if let Some(package) = shown_rows(
        page,
        ui,
        context,
        &shown,
        "packages",
        &list,
        Side::Repositories,
    ) {
        page.open(&package, Side::Repositories, context);
    }
}

/// One list under its id salt and name. Returns the package whose row
/// asked for its detail view, which the caller opens on its own side. The
/// row of the open package is selected when `side` is the side it opened on.
#[must_use = "a dropped package loses the click that asked to open it"]
pub(super) fn shown_rows<'rows, S>(
    page: &mut PackagesPage,
    ui: &mut Ui,
    context: &PageContext<'_>,
    shown: &'rows S,
    salt: &'static str,
    list: &str,
    side: Side,
) -> Option<PackageName>
where
    S: Rows,
    S::Item<'rows>: PackageRow,
{
    let heights = RowHeights::Fixed(row::height(ui, page.open.is_some()));
    let revealed = page.back_to.as_ref().map(|name| name.as_str().to_owned());
    let selected = page.selection(side).map(str::to_owned);
    let mut opened = None;

    let holds = RowList::new(salt, list, heights)
        .reveal(revealed.as_deref())
        .selected(selected.as_deref())
        .show(ui, shown, |ui, item, state| {
            dimmed(ui, context.busy, |ui| {
                if row::show(ui, context, page, &item, state) {
                    opened = Some(item.package().clone());
                }
            });
        });

    if holds
        || revealed.is_none()
        || !(0..shown.len()).any(|index| {
            shown
                .get(index)
                .is_some_and(|item| Some(item.package().as_str()) == revealed.as_deref())
        })
    {
        page.back_to = None;
    }

    opened
}

/// Draws the placeholder rows or the failure banner of the Updates chip.
/// Returns whether the updates are known, so the rows may show.
fn updates_read(ui: &mut Ui, context: &PageContext<'_>, updates: &Updates, compact: bool) -> bool {
    match updates {
        Updates::Known(_) => true,
        Updates::Unread => {
            placeholder(ui, "packages-updates-loading", compact);
            false
        }
        Updates::Failed => {
            unreadable(ui, context, "packages-updates-failed");
            false
        }
    }
}

/// How many packages of the AUR the search finds, 0 while the AUR is off.
fn aur_matches(page: &mut PackagesPage, context: &PageContext<'_>) -> usize {
    if page.search.trim().is_empty() || !context.shows_aur() {
        return 0;
    }

    aur::rows_of(page, context).map_or(0, |rows| rows.len())
}

/// The empty state of a search that only the AUR has an answer to.
fn in_aur(page: &mut PackagesPage, ui: &mut Ui, matches: usize) {
    let ctx = ui.ctx().clone();
    let echo = echoed(page.search.trim());
    let search = [("search", Arg::from(&echo))];
    let title = i18n::text_with(&ctx, "search-nothing-matches", &search);
    let detail = i18n::text(&ctx, "packages-only-in-aur");
    let count = [("count", Arg::from(matches))];
    let show = i18n::text_with(&ctx, "packages-show-in-aur", &count);
    if empty_state_action(ui, icons::SYSTEM_SEARCH, &title, &detail, &show).clicked() {
        page.filter = Filter::Aur;
    }
}

/// The empty state of a search whose `matches` the picked chip all hides.
fn hidden_matches(page: &mut PackagesPage, ui: &mut Ui, matches: usize) {
    let ctx = ui.ctx().clone();
    let chip = i18n::text(&ctx, chips::title_id(page.filter));
    let echo = echoed(page.search.trim());
    let title = i18n::text_with(
        &ctx,
        "packages-nothing-in-filter",
        &[("filter", Arg::from(&*chip)), ("search", Arg::from(&echo))],
    );

    let detail = i18n::text(&ctx, "packages-nothing-in-filter-detail");
    if hidden_matches_state(
        ui,
        Titled {
            title: &title,
            detail: &detail,
        },
        matches,
    ) {
        page.filter = Filter::All;
    }
}

pub fn nothing(page: &mut PackagesPage, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    let search = page.search.trim().to_owned();
    if search.is_empty() {
        let (title, detail) = match page.filter {
            Filter::Updates => ("packages-no-updates", "packages-no-updates-detail"),
            Filter::Orphans => ("packages-no-orphans", "packages-no-orphans-detail"),
            Filter::Optional => ("packages-no-optional", "packages-no-optional-detail"),
            Filter::Explicit | Filter::Installed | Filter::All | Filter::Aur => {
                ("packages-none", "packages-none-detail")
            }
        };

        empty_state(
            ui,
            icons::REPOSITORY,
            &i18n::text(&ctx, title),
            &i18n::text(&ctx, detail),
        );
        return;
    }

    let detail = i18n::text(&ctx, "packages-nothing-matches-detail");
    if search_empty_state(ui, &search, &detail) {
        page.search.clear();
    }
}
