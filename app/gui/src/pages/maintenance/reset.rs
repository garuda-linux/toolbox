//! Overwritten files are kept as backups beside the originals.

use std::borrow::Cow;

use egui::{Align, Id, Label, Layout, ScrollArea, Ui};
use toolbox_gui_kit::theme::show_scroll;
use toolbox_gui_kit::widgets::{
    ButtonKind, CheckRowTexts, Confirmation, Modal, Place, Tone, banner, card, card_row,
    check_row_with_line, confirm_buttons, empty_state, loading_label, no_banner, pill_button,
    pill_width,
};
use toolbox_gui_kit::{UiExt as _, icons};
use toolbox_services::shelf::Question;
use toolbox_system::skel::shelf::{Copying, Pending, SkelRow, replaces_any};

use crate::command::MaintenanceCommand;
use crate::i18n::Arg;
use crate::maintenance::Maintenance;
use crate::pages::PageContext;
use crate::pages::rows::intro;
use crate::{catalog_texts, i18n};

/// The room the footer's buttons take under the list, gaps included.
const BUTTONS_HEIGHT: f32 = 80.0;

pub fn show(ui: &mut Ui, context: &PageContext<'_>) {
    let ctx = ui.ctx().clone();
    let shelf = context.service::<Maintenance>().shelf();
    intro(ui, "maintenance-reset", "maintenance-reset-detail");
    if let Some(cause) = unread(&ctx, context) {
        let title = i18n::text(&ctx, "maintenance-reset-unread");
        empty_state(ui, icons::HELP_ABOUT, &title, &cause);
        return;
    }

    if shelf.rows().is_empty() {
        empty_state(
            ui,
            icons::HELP_ABOUT,
            &i18n::text(&ctx, "maintenance-reset-empty"),
            &i18n::text(&ctx, "maintenance-reset-empty-detail"),
        );
        return;
    }

    outcome(ui, context);
    let resetting = shelf.resetting();
    card(ui, |ui| {
        for (index, entry) in shelf.rows().iter().enumerate() {
            card_row(ui, Place::at(index), |ui| {
                entry_row(ui, context, entry, resetting);
            });
        }
    });

    ui.add_space(ui.tokens().sizes.card_gap);
    if resetting {
        loading_label(ui, &i18n::text(&ctx, "maintenance-reset-busy"));
    } else {
        let text = i18n::text(&ctx, "maintenance-reset-button");
        let width = pill_width(ui, &text);
        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), 0.0),
            Layout::right_to_left(Align::Center),
            |ui| {
                ui.set_min_width(width);
                let chosen = shelf.chosen_count() > 0;
                let button =
                    ui.enabled_ui(chosen, |ui| pill_button(ui, &text, ButtonKind::Primary));

                if button.inner.clicked() {
                    context.commands.send(MaintenanceCommand::Look);
                }
            },
        );
    }

    ask(&ctx, context);
}

/// Why it is not known which settings can be reset.
fn unread(ctx: &egui::Context, context: &PageContext<'_>) -> Option<String> {
    if let Err(problem) = &context.catalogs.skel {
        return Some(catalog_texts::files(ctx, problem));
    }

    let died = context.service::<Maintenance>().defaults_unread();
    died.then(|| i18n::text(ctx, "maintenance-reset-unread-detail").into_owned())
}

fn entry_row(ui: &mut Ui, context: &PageContext<'_>, entry: &SkelRow, resetting: bool) {
    let on = context
        .service::<Maintenance>()
        .shelf()
        .is_chosen(&entry.entry);

    let files = entry.targets.join("\n");
    let line = i18n::text_with(
        ui.ctx(),
        "maintenance-reset-replaces",
        &[("files", Arg::from(&entry.targets.join(", ")))],
    );

    let name = shown_name(ui.ctx(), entry);
    let texts = CheckRowTexts {
        label: &name,
        line: &line,
        full: &files,
    };

    let row = ui.enabled_ui(!resetting, |ui| check_row_with_line(ui, on, texts));
    if row.inner.clicked() {
        context.commands.send(MaintenanceCommand::Choose {
            entry: entry.entry.clone(),
            on: toolbox_plan::Toggle::from_on(!on),
        });
    }
}

fn shown_name(ctx: &egui::Context, row: &SkelRow) -> Cow<'static, str> {
    i18n::text_or(ctx, &format!("catalog-skel-{}", row.entry), &row.name)
}

fn outcome(ui: &mut Ui, context: &PageContext<'_>) {
    let shelf = context.service::<Maintenance>().shelf();
    let outcome = shelf.outcome();
    if !outcome.done || shelf.resetting() {
        no_banner(ui);
        return;
    }

    let ctx = ui.ctx().clone();
    if outcome.failed.is_empty() && outcome.copied == 0 {
        let text = i18n::text(&ctx, "maintenance-reset-nothing");
        banner(ui, Tone::Neutral, &text, &[]);
    } else if outcome.failed.is_empty() {
        let done = match outcome.created {
            0 => "maintenance-reset-copied",
            _ => "maintenance-reset-copied-new",
        };

        let counts = [
            ("count", Arg::from(outcome.copied)),
            ("new", Arg::from(outcome.created)),
        ];

        let mut text = i18n::text_with(&ctx, done, &counts).into_owned();
        if outcome.copied > outcome.created {
            text = format!("{text} {}", i18n::text(&ctx, "maintenance-reset-backups"));
        }

        banner(ui, Tone::Success, &text, &[]);
    } else {
        let names: Vec<_> = outcome
            .failed
            .iter()
            .map(|name| {
                let row = shelf.rows().iter().find(|row| row.name == *name);
                row.map_or(Cow::Borrowed(name.as_str()), |row| shown_name(&ctx, row))
            })
            .collect();

        let names = names.join(", ");
        let text = i18n::text_with(
            &ctx,
            "maintenance-reset-failed",
            &[("names", Arg::from(&names))],
        );

        banner(ui, Tone::Warning, &text, &[]);
    }

    ui.add_space(ui.tokens().sizes.card_gap);
}

/// The question waits for the look at the home. When every file equals
/// its default the shelf asks nothing, and the banner says so.
fn ask(ctx: &egui::Context, context: &PageContext<'_>) {
    let shelf = context.service::<Maintenance>().shelf();
    let looked = match shelf.question() {
        Question::Idle => return,
        Question::Looking => None,
        Question::Found(files) => Some(files.as_slice()),
    };

    let count = shelf.chosen_count();
    let title = i18n::text_with(
        ctx,
        "maintenance-reset-question",
        &[("count", Arg::from(count))],
    );

    let close = i18n::text(ctx, "dialog-close");

    let outcome = Modal::new(Id::unique("toolbox_gui::maintenance::reset"), &title)
        .title_bar(&close)
        .show(ctx, |ui| {
            let Some(files) = looked else {
                loading_label(ui, &i18n::text(ctx, "maintenance-reset-looking"));
                return None;
            };

            let intro = if replaces_any(files) {
                "maintenance-reset-intro"
            } else {
                "maintenance-reset-intro-new"
            };

            let listed = [("count", Arg::from(files.len()))];
            ui.add(Label::new(i18n::text_with(ctx, intro, &listed)).wrap());
            ui.add_space(ui.tokens().sizes.card_gap);

            // The dialog is no taller than the window, so a long list
            // scrolls and leaves Cancel and Reset in sight.
            show_scroll(
                ui,
                ScrollArea::vertical()
                    .max_height((ui.available_height() - BUTTONS_HEIGHT).max(0.0))
                    .auto_shrink([false, true]),
                |ui| file_lines(ui, files),
            );

            confirm_buttons(
                ui,
                &i18n::text(ctx, "common-cancel"),
                &i18n::text(ctx, "maintenance-reset-confirm"),
                ButtonKind::Danger,
            )
        });

    if outcome.inner == Some(Confirmation::Confirmed) {
        context.commands.send(MaintenanceCommand::Reset);
    }

    if outcome.closed || outcome.inner.is_some() {
        context.commands.send(MaintenanceCommand::CloseQuestion);
    }
}

/// Each file a reset copies, those the home lacks marked new.
fn file_lines(ui: &mut Ui, files: &[Pending]) {
    for file in files {
        let target = format!("~/{}", file.file.display());
        let shown = if file.copying == Copying::New {
            i18n::text_with(
                ui.ctx(),
                "maintenance-reset-new",
                &[("file", Arg::from(&target))],
            )
            .into_owned()
        } else {
            target
        };

        ui.add(Label::new(egui::RichText::new(shown).monospace()).wrap());
    }
}
