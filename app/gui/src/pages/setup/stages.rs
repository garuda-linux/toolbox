use std::borrow::Cow;

use egui::{Label, Ui};
use toolbox_catalog::ToggleEntry;
use toolbox_core::features::console::ending::Ending;
use toolbox_core::features::toggles::summary::summary as queued;
use toolbox_gui_kit::widgets::{
    ActionRow, ButtonKind, Place, Tone, card, card_row, large_heading, pill_button, status_tile,
    text_link,
};
use toolbox_gui_kit::{UiExt as _, icons};

use super::{SetupPage, Stage};
use crate::boot::Boot;
use crate::catalogs::CatalogId;
use crate::command::{HomeCommand, UiCommand};
use crate::i18n;
use crate::i18n::Arg;
use crate::page::PageId;
use crate::pages::home::restart;
use crate::pages::toggles::catalog_text;
use crate::pages::{PageContext, about};

const LINKS: [(&str, &str); 3] = [
    ("setup-forum", about::FORUM),
    ("setup-garuda-wiki", about::GARUDA_WIKI),
    ("setup-arch-wiki", about::ARCH_WIKI),
];

/// The names of what the assistant's picks queue, as the summary and the
/// success page list them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picks {
    install: Vec<String>,
    remove: Vec<String>,
    units: Vec<String>,
}

impl Picks {
    /// `None` while the catalog could not be read.
    pub fn of(ctx: &egui::Context, context: &PageContext<'_>) -> Option<Self> {
        let Ok(catalog) = &context.catalogs.setup.catalog else {
            return None;
        };

        let picks = queued(catalog, context.snapshot, context.changes);
        let names = |entries: &[&ToggleEntry]| -> Vec<String> {
            entries
                .iter()
                .map(|entry| {
                    catalog_text(ctx, CatalogId::Setup, entry.id().as_str(), entry.title())
                })
                .collect()
        };

        Some(Self {
            install: names(&picks.install),
            remove: names(&picks.remove),
            units: picks
                .units
                .iter()
                .chain(&picks.user_units)
                .map(ToString::to_string)
                .collect(),
        })
    }

    pub(super) const fn is_empty(&self) -> bool {
        self.install.is_empty() && self.remove.is_empty() && self.units.is_empty()
    }

    /// A row per kind of change that has one, headed by the text `ids`
    /// name for installs, removals and services.
    fn card(&self, ui: &mut Ui, [install, remove, units]: [&str; 3]) {
        let ctx = ui.ctx().clone();
        let groups = [
            (install, &self.install),
            (remove, &self.remove),
            (units, &self.units),
        ];

        card(ui, |ui| {
            let shown = groups.iter().filter(|(_, listed)| !listed.is_empty());
            for (index, (id, listed)) in shown.enumerate() {
                let count = listed.len();
                let heading = i18n::text_with(&ctx, id, &[("count", Arg::from(count))]);
                let listing = listed.join(", ");
                card_row(ui, Place::at(index), |ui| {
                    ActionRow::new(icons::CHECKMARK, &heading)
                        .detail(&listing)
                        .show_without_actions(ui);
                });
            }
        });
    }
}

fn title(ui: &mut Ui, text: &str) {
    large_heading(ui, text, 2);
    ui.add_space(ui.tokens().sizes.heading_gap);
}

fn paragraph(ui: &mut Ui, text: &str) {
    ui.add(Label::new(text).wrap());
    ui.add_space(ui.tokens().sizes.card_gap);
}

/// What the assistant does, in the order it does it.
pub fn welcome(ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    let text = |id: &str| i18n::text(&ctx, id);
    title(ui, &text("setup-welcome-title"));
    paragraph(ui, &text("setup-welcome-text"));

    let parts = [
        (
            icons::VIEW_LIST_DETAILS,
            "setup-welcome-pick",
            "setup-welcome-pick-detail",
        ),
        (
            icons::CHECKMARK,
            "setup-welcome-check",
            "setup-welcome-check-detail",
        ),
        (
            icons::RUN_INSTALL,
            "setup-welcome-apply",
            "setup-welcome-apply-detail",
        ),
    ];

    card(ui, |ui| {
        for (index, (icon, heading, detail)) in parts.into_iter().enumerate() {
            card_row(ui, Place::at(index), |ui| {
                ActionRow::new(icon, &text(heading))
                    .detail(&text(detail))
                    .show_without_actions(ui);
            });
        }
    });
}

/// The step's name alone, as its number stands over the progress bar.
pub(super) fn step_heading(ui: &mut Ui, name: &str) {
    title(ui, name);
}

pub fn summary(ui: &mut Ui, picks: Option<&Picks>) {
    let ctx = ui.ctx().clone();
    title(ui, &i18n::text(&ctx, "setup-summary"));
    let Some(picks) = picks else {
        return;
    };

    if picks.is_empty() {
        paragraph(ui, &i18n::text(&ctx, "setup-nothing"));
        return;
    }

    picks.card(ui, ["setup-install", "setup-remove", "setup-units"]);
    ui.add_space(ui.tokens().sizes.card_gap);
    paragraph(ui, &i18n::text(&ctx, "setup-review-note"));
}

pub fn success(ui: &mut Ui, context: &PageContext<'_>, page: &mut SetupPage) {
    let ctx = ui.ctx().clone();
    let text = |id: &str| i18n::text(&ctx, id);
    ui.horizontal(|ui| {
        _ = status_tile(ui, Tone::Success);
        large_heading(ui, &text("setup-success"), 2);
    });
    ui.add_space(ui.tokens().sizes.heading_gap);

    if !page.told_home {
        page.told_home = true;
        context.commands.send(HomeCommand::SetupFinished);
    }

    // Only a run that changed the system has something a restart would start.
    let (ready, changed) = match page.ending {
        Some(Ending::Tested) => ("setup-ready-tested", false),
        Some(Ending::Nothing) => ("setup-ready-nothing", false),
        Some(Ending::Applied | Ending::Partly { skipped: _ }) => ("setup-ready", true),
        None if !context.changes.is_empty() => ("setup-ready-unpicked", false),
        None => ("setup-ready", false),
    };

    paragraph(ui, &text(ready));
    if !context.changes.is_empty() && !context.busy {
        waiting(ui, context);
    }

    if changed
        && let Some((_, picks)) = &page.applied
        && !picks.is_empty()
    {
        picks.card(ui, ["setup-installed", "setup-removed", "setup-enabled"]);
        ui.add_space(ui.tokens().sizes.card_gap);
    }

    if changed {
        paragraph(ui, &text("setup-restart-note"));
    }

    let finish = if changed {
        ButtonKind::Soft
    } else {
        ButtonKind::Primary
    };

    ui.horizontal(|ui| {
        if changed {
            let pressed = ui
                .enabled_ui(!context.busy, |ui| {
                    pill_button(ui, &text("setup-restart"), ButtonKind::Primary)
                })
                .inner;

            if pressed.clicked() {
                page.asking_to_restart = true;
            }
        }

        if pill_button(ui, &text("setup-finish-setup"), finish).clicked() {
            page.stage = Stage::Welcome;
            context.commands.send(UiCommand::Navigate(PageId::Home));
        }
    });

    ui.add_space(ui.tokens().sizes.block_gap);
    links(ui, &text);

    restart::ask(&ctx, context, &mut page.asking_to_restart);
}

/// The queue's own bar is hidden here, so the page names what still waits.
fn waiting(ui: &mut Ui, context: &PageContext<'_>) {
    let ctx = ui.ctx().clone();
    let menu = context.service::<Boot>().menu();
    let changes: Vec<String> = menu
        .name_defaults(context.changes.views())
        .iter()
        .map(|view| i18n::changes::sentence(&ctx, &view.summary))
        .collect();

    let count = [("count", Arg::from(changes.len()))];
    let heading = i18n::text_with(&ctx, "setup-waiting", &count);
    let listing = changes.join(", ");
    card(ui, |ui| {
        card_row(ui, Place::at(0), |ui| {
            ActionRow::new(icons::DOCUMENT_PREVIEW, &heading)
                .detail(&listing)
                .show_without_actions(ui);
        });
    });

    ui.add_space(ui.tokens().sizes.card_gap);
    paragraph(ui, &i18n::text(&ctx, "setup-waiting-note"));
}

fn links(ui: &mut Ui, text: &impl Fn(&str) -> Cow<'static, str>) {
    let ctx = ui.ctx().clone();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = ui.tokens().sizes.block_gap;
        for (id, url) in LINKS {
            let name = text(id);
            if text_link(ui, &name, &name).on_hover_text(url).clicked() {
                crate::links::open(&ctx, url);
            }
        }
    });
}
