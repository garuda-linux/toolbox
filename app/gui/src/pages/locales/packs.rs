use std::sync::Arc;

use egui::Ui;
use egui::text::LayoutJob;
use toolbox_core::features::locales::view::pack_rows;
use toolbox_core::features::locales::{PackOrder, pack_pick};
use toolbox_core::features::toggles::shown::Control;
use toolbox_gui_kit::row_cache::{RowCache, Same};
use toolbox_gui_kit::widgets::{ListItem, RowList, RowState, Tone};
use toolbox_plan::PackageName;

use super::list::{Line, control_row, cut_detail, heights};
use crate::command::LocaleCommand;
use crate::i18n;
use crate::i18n::Arg;
use crate::pages::PageContext;
use crate::pages::locales::list::RowControl;
use crate::pages::rows::Look;
use crate::pages::toggles::control::Setting;

/// One pack as the list shows it, its texts made once.
#[derive(Debug)]
pub struct PackItem {
    title: String,
    detail: Arc<LayoutJob>,
    installed: bool,
    on: bool,
    queued: bool,
    package: PackageName,
}

/// The packs the search finds, and how many of them are missing.
#[derive(Debug)]
pub struct Packs {
    pub items: Vec<PackItem>,
    /// Packs before the search, so the search tells no match from none.
    pub all: usize,
    pub missing: usize,
}

pub type Rows = RowCache<(PackOrder, Same<toolbox_state::Snapshot>, u64, Look), Packs>;

impl ListItem for PackItem {
    fn key(&self) -> &str {
        &self.title
    }

    fn name(&self) -> &str {
        &self.title
    }

    fn acts(&self) -> bool {
        false
    }
}

pub fn rows(
    ui: &Ui,
    context: &PageContext<'_>,
    order: PackOrder,
    search: &str,
    cache: &mut Rows,
) -> Arc<Packs> {
    let ctx = ui.ctx();
    let rest = (
        order,
        Same::of(context.snapshot),
        context.revision,
        Look::of(ui),
    );

    cache.get(&[search], rest, || {
        let rows = pack_rows(context.snapshot, context.changes);
        let found = pack_pick(&rows, order, search);

        let items = found
            .iter()
            .map(|row| {
                let locale = super::system::choice(
                    ctx,
                    row.pack.locale.as_str(),
                    row.language(),
                    row.territory(),
                );

                let detail = i18n::text_with(
                    ctx,
                    "locales-pack-detail",
                    &[
                        ("base", Arg::from(row.pack.base.as_str())),
                        ("locale", Arg::from(&locale)),
                    ],
                );

                PackItem {
                    title: row.pack.package.as_str().to_owned(),
                    detail: cut_detail(ui, &detail),
                    installed: row.installed,
                    on: row.is_on(),
                    queued: row.queued.is_some(),
                    package: row.pack.package.clone(),
                }
            })
            .collect();

        Packs {
            items,
            all: rows.len(),
            missing: found.iter().filter(|row| row.is_missing()).count(),
        }
    })
}

pub fn show(ui: &mut Ui, context: &PageContext<'_>, items: &[PackItem]) {
    let name = i18n::text(ui.ctx(), "locales-packs-list");
    RowList::new("language-packs", &name, heights(ui))
        .show(ui, items, |ui, item, state| row(ui, context, item, state));
}

fn row(ui: &mut Ui, context: &PageContext<'_>, item: &PackItem, state: &RowState) {
    let status = if item.installed {
        ("locales-pack-installed", Tone::Success)
    } else {
        ("locales-pack-missing", Tone::Neutral)
    };

    let line = Line {
        title: &item.title,
        detail: &item.detail,
        status: Some(status),
        queued: item.queued.then_some("common-changes-with-apply"),
    };

    // A pack is a package, so it has the package buttons, not a switch.
    let control = if item.on {
        Control::Remove
    } else {
        Control::Install
    };

    let shown = RowControl {
        control,
        setting: Setting::Button,
        on: item.on,
    };

    control_row(ui, context, state, &line, shown, || {
        LocaleCommand::TogglePack {
            package: item.package.clone(),
            on: toolbox_plan::Toggle::from_on(!item.on),
        }
    });
}
