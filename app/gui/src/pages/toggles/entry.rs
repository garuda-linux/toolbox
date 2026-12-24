use std::path::{Path, PathBuf};
use std::sync::Arc;

use egui::{Label, Rect, Response, Ui};
use toolbox_catalog::{Check, ToggleEntry};
use toolbox_core::features::protection_text_id;
use toolbox_core::features::search::Needle;
use toolbox_core::features::toggles::shown::{Control, Entry};
use toolbox_gui_kit::UiExt as _;
use toolbox_gui_kit::icons::Icon;
use toolbox_gui_kit::widgets::{
    RowState, Tone, Wrap, dim_picture, field_note, paint_icon, queued_tag, row_height, row_menu,
    split_row_in, status_dot, text_block_height,
};
use toolbox_plan::{PackageName, Toggle};

use super::control::{self, Setting};
use super::listed::{EntryRow, EntryRows};
use super::{catalog_text, has_banner};
use crate::artwork::Artwork;
use crate::catalogs::{self, CatalogId};
use crate::command::AppCommand;
use crate::i18n;
use crate::i18n::Arg;
use crate::pages::PageContext;
use crate::pages::rows::{
    Initial, actions, package_picture, picture_height, picture_or_initial, picture_slot,
};
use crate::refused::Shown as _;
use crate::toggle_pages::{TogglePages, ToggleRefusal};

#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub catalog: CatalogId,
    /// A plan runs, so the control rests.
    pub busy: bool,
}

/// A row's height before it was laid out: the title and one line of
/// description. A description of two lines grows it.
pub fn estimate(ui: &Ui) -> f32 {
    row_height(
        ui,
        text_block_height(ui, 1).max(picture_height(ui, Wrap::Wrapped)),
    )
}

pub fn show(
    ui: &mut Ui,
    context: &PageContext<'_>,
    place: Place,
    row: &EntryRow,
    state: &RowState,
) {
    let setting = if place.catalog == CatalogId::Settings {
        Setting::Switch
    } else {
        Setting::Button
    };

    let width = control::width(ui, row.control, setting);

    let refused = context
        .service::<TogglePages>()
        .refusal(place.catalog, &row.id)
        .filter(|refused| has_banner(refused))
        .map(|refused| (&state.response, refused));

    split_row_in(
        ui,
        state.row,
        width,
        |ui| {
            ui.horizontal_top(|ui| {
                let at = picture_slot(ui, Wrap::Wrapped);
                ui.vertical(|ui| text(ui, row, setting, refused));

                dim_picture(ui, at, !row.changeable, |ui| {
                    let initial = Initial {
                        shown: &row.title,
                        package: &row.tile_package,
                    };

                    if let Some(glyph) = row.glyph {
                        paint_glyph(ui, at, glyph);
                    } else if let Some(picture) = &row.picture {
                        picture_or_initial(ui, picture, at, initial);
                    } else {
                        let pictures = context.service::<Artwork>().pictures();
                        package_picture(ui, pictures, row.package.as_ref(), initial, at);
                    }
                });
            });
        },
        |ui| {
            // `control::width` reserves exactly menu, gap and control. egui's
            // item spacing on top would overflow the slot and widen the card
            // row after row.
            ui.spacing_mut().item_spacing.x = 0.0;

            // The website and the name are no change, so only the
            // control rests while a plan runs.
            row_menu(ui, state, &row.menu, |ui| {
                actions::menu::<EntryRows>(ui, row, context.commands);
            });
            ui.add_space(ui.tokens().sizes.control_gap);

            let shown = control::Shown {
                control: row.control,
                on: row.on,
                title: &row.title,
                enabled: row.changeable && !place.busy,
                unknown: row.unknown,
                setting,
            };

            if control::show(ui, shown, state) {
                context.commands.send(AppCommand::ToggleEntry {
                    catalog: place.catalog,
                    entry: row.id.clone(),
                    wish: Toggle::from_on(!row.on),
                });
            }
        },
    );
}

/// The row's icon, plain and centred in the picture slot, so the row
/// lines up with the rows that have pictures.
pub fn paint_glyph(ui: &Ui, at: Rect, glyph: Icon) {
    paint_icon(ui, at.center(), glyph.for_row());
}

fn text(
    ui: &mut Ui,
    row: &EntryRow,
    setting: Setting,
    refused: Option<(&Response, &ToggleRefusal)>,
) {
    toolbox_gui_kit::widgets::title_line(ui, Wrap::Wrapped, |ui| {
        ui.label(Arc::clone(&row.title_job));
        if let Some((note, tone)) = &row.note {
            queued_tag(ui, note, *tone);
        }

        // A resting switch needs its reason in sight. A button row keeps
        // its button, and the page's banner speaks for it.
        if row.unknown && setting == Setting::Switch {
            let unknown = i18n::text(ui.ctx(), "toggles-state-unknown-tag");
            queued_tag(ui, &unknown, Tone::Neutral);
        }

        if let Some(status) = &row.status {
            status_dot(ui, status, Tone::Success);
        }
    });

    // The reason takes the description's place, so the control stays under
    // the pointer.
    if let Some((response, refused)) = refused {
        field_note(ui, response, "", Some(&refused.text(ui.ctx())));
    } else {
        ui.add(Label::new(Arc::clone(&row.description)));
    }
}

/// Whether `query` is in the entry's title or description, as the user
/// reads them.
pub fn matches(ctx: &egui::Context, id: CatalogId, entry: &Entry<'_>, query: &Needle) -> bool {
    if query.is_empty() {
        return true;
    }

    let title = catalog_text(ctx, id, entry.entry.id().as_str(), entry.entry.title());
    query.is_in(&title) || query.is_in(&description(ctx, id, entry))
}

pub fn description(ctx: &egui::Context, id: CatalogId, entry: &Entry<'_>) -> String {
    catalog_text(
        ctx,
        id,
        &format!("{}-description", entry.entry.id()),
        entry.entry.description(),
    )
}

/// What the entry waits for, as a tag beside its title: the apply, or an
/// entry it needs. A package installs or removes, a setting turns on or
/// off.
pub fn note(
    ctx: &egui::Context,
    id: CatalogId,
    entry: &Entry<'_>,
    kind: Control,
) -> Option<(std::borrow::Cow<'static, str>, Tone)> {
    if let Some(why) = entry.state.kept {
        let text = i18n::text(ctx, protection_text_id(why));
        return Some((text, Tone::Neutral));
    }

    if let Some(wish) = entry.state.queued {
        let text = control::queued_text(wish, kind);
        return Some((i18n::text(ctx, text), Tone::Accent));
    }

    if entry.changeable() {
        return None;
    }

    let names = entry
        .requires
        .iter()
        .map(|needed| catalog_text(ctx, id, needed.id().as_str(), needed.title()))
        .collect::<Vec<_>>()
        .join(", ");

    let text = if entry.requires_any {
        "toggles-needs-any"
    } else {
        "toggles-needs"
    };

    Some((
        i18n::text_with(ctx, text, &[("names", Arg::from(&names))]),
        Tone::Neutral,
    ))
}

/// The text id of what the entry is in the system, beside its title. The
/// Settings page leaves it out, its switch shows it.
pub fn status(catalog: CatalogId, entry: &Entry<'_>, kind: Control) -> Option<&'static str> {
    let on = entry.state.queued.is_none() && entry.state.system == Some(Toggle::On);
    match kind {
        Control::Remove => Some("packages-installed"),
        Control::Switch if on && catalog != CatalogId::Settings => Some("toggles-enabled"),
        Control::Switch | Control::Install | Control::TakeBack => None,
    }
}

/// What picks the hue of the entry's letter tile: the package it checks,
/// so it matches the package's tile on other pages, else its catalog id.
pub(super) fn tile_package(entry: &ToggleEntry) -> &str {
    checked_package(entry).map_or_else(|| entry.id().as_str(), PackageName::as_str)
}

/// The package whose picture the entry shows when the icon theme and the
/// catalog have none.
pub(super) const fn checked_package(entry: &ToggleEntry) -> Option<&PackageName> {
    match entry.check() {
        Check::Package(package) => Some(package),
        Check::Service(_) | Check::UserService(_) | Check::Group(_) | Check::UserConfig(_) => None,
    }
}

/// The entry's picture: the icon theme's own when it has one, else the
/// one the catalog ships.
pub(super) fn picture_file(
    context: &PageContext<'_>,
    id: CatalogId,
    entry: &Entry<'_>,
) -> Option<PathBuf> {
    let themed = context.service::<Artwork>().app_icons().and_then(|icons| {
        catalogs::icon_names(entry.entry)
            .iter()
            .find_map(|name| icons.get(name).map(Path::to_path_buf))
    });

    themed.or_else(|| {
        entry
            .entry
            .icon()
            .map(|name| context.catalogs.get(id).icon_dir.join(name))
    })
}
