//! The chips above the list: the repositories' counts, the AUR chip and the
//! chips of an index that is still read or cannot be.

use egui::{Ui, vec2};
use toolbox_core::features::packages::list::{Counts, Filter};
use toolbox_gui_kit::UiExt as _;
use toolbox_gui_kit::widgets::{Chip, chip, counted_chips};

use super::super::PackagesPage;
use crate::i18n;

/// A chip's filter and its count.
type Counted = (Filter, Option<usize>);

#[derive(Clone, Copy, Debug)]
pub(super) enum AurChip {
    /// The AUR is off and its chip hides.
    Off,
    /// Its copy is not read yet, so the chip counts nothing.
    Reading,
    Counted(usize),
}

/// What the chips count. A count that is not known shows none.
#[derive(Clone, Copy, Debug)]
pub(super) struct ChipCounts {
    /// `None` without pacman's databases.
    pub repository: Option<Counts>,
    pub updates_known: bool,
    pub aur: AurChip,
}

/// The text id of a chip's title.
pub(super) const fn title_id(filter: Filter) -> &'static str {
    match filter {
        Filter::Explicit => "packages-filter-explicit",
        Filter::Installed => "packages-filter-installed",
        Filter::Updates => "packages-filter-updates",
        Filter::Orphans => "packages-filter-orphans",
        Filter::Optional => "packages-filter-optional",
        Filter::All => "packages-filter-all",
        Filter::Aur => "packages-filter-aur",
    }
}

/// The chips while the index is read or cannot be: the repository's are off
/// and count nothing, the AUR's stays as far as it is on.
pub(super) fn idle_filters(page: &mut PackagesPage, ui: &mut Ui, aur_on: bool) {
    let aur = if aur_on {
        AurChip::Reading
    } else {
        AurChip::Off
    };

    filters(
        page,
        ui,
        ChipCounts {
            repository: None,
            updates_known: false,
            aur,
        },
    );
}

/// The repository chips go off without pacman's databases, as their
/// counts would only be zeros. The AUR's chip needs none of them.
pub(super) fn filters(page: &mut PackagesPage, ui: &mut Ui, counts: ChipCounts) {
    let repository = counts.repository;
    let count = |pick: fn(Counts) -> usize| repository.map(pick);
    let mut chips = vec![
        (Filter::Explicit, count(|known| known.explicit)),
        (Filter::Installed, count(|known| known.installed)),
        (
            Filter::Updates,
            count(|known| known.updates).filter(|_| counts.updates_known),
        ),
        (Filter::Orphans, count(|known| known.orphans)),
        (Filter::Optional, count(|known| known.optional)),
        (Filter::All, count(|known| known.all)),
    ];

    match counts.aur {
        AurChip::Off => {}
        AurChip::Reading => chips.push((Filter::Aur, None)),
        AurChip::Counted(aur) => chips.push((Filter::Aur, Some(aur))),
    }

    let picked = if repository.is_some() {
        group(ui, &chips, page.filter)
    } else {
        resting(ui, &chips, page.filter)
    };

    if let Some(filter) = picked {
        page.filter = filter;
    }
}

/// The chips as the one Tab stop of their group.
fn group(ui: &mut Ui, chips: &[Counted], current: Filter) -> Option<Filter> {
    let ctx = ui.ctx().clone();
    let shown: Vec<_> = chips
        .iter()
        .map(|&(filter, count)| {
            let count = count.map(|count| count.to_string());
            (filter, i18n::text(&ctx, title_id(filter)), count)
        })
        .collect();

    let options: Vec<_> = shown
        .iter()
        .map(|(filter, title, count)| Chip {
            id: *filter,
            title,
            count: count.as_deref(),
        })
        .collect();

    counted_chips(ui, "packages-filters", &options, current).value
}

/// The chips while only the AUR's can be picked, so no group moves over them.
fn resting(ui: &mut Ui, chips: &[Counted], current: Filter) -> Option<Filter> {
    let ctx = ui.ctx().clone();
    let gap = ui.tokens().sizes.control_gap;
    let mut picked = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(gap, gap);
        for &(filter, shown) in chips {
            let title = i18n::text(&ctx, title_id(filter));
            let number = shown.map(|number| number.to_string());
            let selected = filter == current;
            let response = ui.add_enabled(filter == Filter::Aur, |ui: &mut Ui| {
                chip(ui, &title, number.as_deref(), selected)
            });

            if response.clicked() {
                picked = Some(filter);
            }
        }
    });

    picked
}
