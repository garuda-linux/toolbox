//! The Packages page: every repository package and every installed one,
//! filtered by chips and a search, with a detail page per package.
//!
//! Install and Remove queue the package like Discover's apps do. With the
//! setting on, the AUR chip lists the AUR's packages apart from the
//! repositories'.

mod aur;
mod detail;
mod list;
mod remove;
mod row;
pub use row::{repository, version_line};
#[cfg(test)]
mod tests;

use std::sync::Arc;

use egui::Ui;
use toolbox_core::features::packages::aur::AurCatalog;
use toolbox_core::features::packages::graph::Removal;
use toolbox_core::features::packages::list::{Catalog, Filter, View};
use toolbox_gui_kit::UiExt as _;
use toolbox_gui_kit::fonts::{BODY, Weight, font};
use toolbox_gui_kit::row_cache::{RowCache, Same};
use toolbox_gui_kit::widgets::Tone;
use toolbox_gui_kit::widgets::columns::{self, Columns};
use toolbox_plan::PackageName;

use super::rows::refused_page_banner;
use super::{PageContext, PageView, place_of, plan_running};
use crate::command::PackagesCommand;
use crate::packages::Packages;
use crate::page::PageId;

#[derive(Debug, Default)]
pub struct PackagesPage {
    search: String,
    filter: Filter,
    /// The package the detail page shows and its side, `None` for the list.
    open: Option<(PackageName, Side)>,
    /// The packages the detail page came through, each with the side it
    /// showed, the first one opened from the list first. Back returns to
    /// the last of them.
    trail: Vec<(PackageName, Side)>,
    /// Whether the page is too narrow for the list and the details side by
    /// side, the details then replace the list.
    narrow: bool,
    /// The details just replaced the row or link that had the focus.
    focus_back: bool,
    unfolded: Unfolded,
    view: RowCache<ViewKey, View>,
    aur_view: RowCache<Same<AurCatalog>, Vec<usize>>,
    history: detail::HistoryRows,
    facts: detail::FactRows,
    targets: detail::TargetRows,
    file_filter: String,
    files: detail::FileRows,
    aur_asked: bool,
    removing: Option<Removal>,
    installing: Option<PackageName>,
    back_to: Option<PackageName>,
    /// What the AUR lists against while pacman's index cannot be read. One
    /// for the page, so the cached view knows it in the next frame.
    unread_index: Arc<Catalog>,
}

/// What the reader opened on the detail page. Every package starts with
/// its lists cut, the files folded and the history open.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each part of the page folds on its own"
)]
pub struct Unfolded {
    pub depends: bool,
    pub libraries: bool,
    pub make_depends: bool,
    pub required_by: bool,
    pub optional: bool,
    pub files: bool,
    pub history_folded: bool,
    pub history_all: bool,
}

/// What a view comes from besides the search: the filter, the index and
/// the status reading that holds the pending updates.
type ViewKey = (Filter, Same<Catalog>, u64);

impl PageView for PackagesPage {
    /// The list and the details each scroll on their own, so the page
    /// body has no scroll area of its own.
    fn shape(&self) -> toolbox_gui_kit::widgets::BodyShape {
        toolbox_gui_kit::widgets::BodyShape::Panes {
            width: f32::INFINITY,
        }
    }

    fn header(&mut self, ui: &mut Ui, context: &PageContext<'_>) -> bool {
        list::header(self, ui, context);
        true
    }

    fn ui(&mut self, ui: &mut Ui, context: &PageContext<'_>) {
        plan_running(ui, context);
        let refused = context.service::<Packages>().refusal();
        refused_page_banner(ui, context, refused, Tone::Error, PageId::Packages);
        list::top(self, ui, context);
        ui.add_space(ui.tokens().sizes.header_gap);

        if self.escape_back(ui) {
            self.back(context);
        }

        self.narrow = columns::is_narrow(ui.available_width());
        Columns::new("packages-columns")
            .open(self.open.is_some())
            .subjects((self.filter, self.search.trim()), &self.open)
            .show(
                ui,
                self,
                |ui, page| list::column(page, ui, context),
                |ui, page| detail::body(page, ui, context),
            );

        remove::dialog(self, ui.ctx(), context);
        aur::install::dialog(self, ui.ctx(), context);
    }

    fn place(&self) -> u64 {
        place_of(&self.open.as_ref().map(|(package, _)| package))
    }
}

/// Which list a package shows in, and which side of it its detail page
/// shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    Repositories,
    Aur,
}

impl PackagesPage {
    /// Back returns to the list searched for the package.
    pub fn reveal(&mut self, package: &PackageName, side: Side) {
        self.search_for(package.as_str(), side);
        self.opens(package, side);
    }

    pub fn search_for(&mut self, text: &str, side: Side) {
        text.clone_into(&mut self.search);
        self.filter = match side {
            Side::Repositories => Filter::All,
            Side::Aur => Filter::Aur,
        };
        self.open = None;
        self.trail.clear();
    }

    fn opens(&mut self, package: &PackageName, side: Side) {
        self.open = Some((package.clone(), side));
        self.unfolded = Unfolded::default();
        self.file_filter.clear();
    }

    fn open(&mut self, package: &PackageName, side: Side, context: &PageContext<'_>) {
        // The arrow keys open a row before Space or a click asks for it again.
        if self
            .open
            .as_ref()
            .is_some_and(|(open, open_side)| open == package && *open_side == side)
        {
            return;
        }

        self.trail.clear();

        self.show(package, side, context);
    }

    /// Opens the detail page of `package` from the one that shows, which
    /// Back returns to.
    fn follow(&mut self, package: &PackageName, side: Side, context: &PageContext<'_>) {
        if let Some(from) = self.open.take() {
            self.trail.push(from);
        }

        self.show(package, side, context);
    }

    /// The open package as the list of `side` shows it. Another side's
    /// list has no selected row.
    fn selection(&self, side: Side) -> Option<&str> {
        self.open
            .as_ref()
            .filter(|(_, open_side)| *open_side == side)
            .map(|(package, _)| package.as_str())
    }

    /// Escape returns from the details like Back does, unless a question
    /// of the page is open, which answers Escape itself.
    fn escape_back(&self, ui: &Ui) -> bool {
        self.open.is_some()
            && self.removing.is_none()
            && self.installing.is_none()
            && crate::shell::take_escape(ui)
    }

    /// Back to the package the detail page came from, else to the list.
    fn back(&mut self, context: &PageContext<'_>) {
        match self.trail.pop() {
            Some((previous, side)) => self.show(&previous, side, context),
            None => self.close(),
        }
    }

    /// Back to the list, with the row of the last package focused again.
    fn close(&mut self) {
        self.trail.clear();
        self.back_to = self.open.take().map(|(package, _)| package);
    }

    fn show(&mut self, package: &PackageName, side: Side, context: &PageContext<'_>) {
        self.opens(package, side);
        self.focus_back = self.narrow;

        context
            .commands
            .send(PackagesCommand::Show(package.clone()));
    }
}

/// A wrapped line of text and links as tall as a link's line, so the
/// text sits where a plain label would. egui's row is otherwise
/// `interact_size` tall, nearly a pill.
fn text_line(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    let link = font(ui.style(), Weight::Medium, BODY);
    let height = ui.fonts_mut(|fonts| fonts.row_height(&link));
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = height;
        ui.horizontal_wrapped(add);
    });
}
