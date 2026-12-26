use egui::Ui;
use toolbox_core::features::maintenance::page::{PageTool, installed};
use toolbox_core::features::maintenance::{
    CLEANUP_OPERATIONS, Operation, RunNow, Tool, cleanup_queued, upgrade_queued,
};
use toolbox_core::features::merges::is_queued;
use toolbox_core::features::status::cleanup_detail_id;
use toolbox_gui_kit::widgets::{ActionRow, ButtonKind, PillButton, text_button};
use toolbox_gui_kit::{Loadable, UiExt as _, icons};
use toolbox_plan::UnitName;
use toolbox_services::home::{Overview, leftovers};
use toolbox_system::HealthLevel;

use super::super::HomePage;
use super::{run_button, run_row};
use crate::command::{HomeCommand, MaintenanceCommand, Reveal, UiCommand};
use crate::home::Home;
use crate::i18n;
use crate::i18n::Arg;
use crate::packages::Packages;
use crate::page::PageId;
use crate::pages::PageContext;
use crate::pages::rows::more::{item, more};

pub(super) fn updates(
    page: &mut HomePage,
    ui: &mut Ui,
    context: &PageContext<'_>,
    overview: &Overview<'_>,
) {
    let ctx = ui.ctx().clone();
    let count = overview.updates;
    let title = i18n::text_with(&ctx, "home-updates", &[("count", Arg::from(count))]);
    let detail = i18n::text(&ctx, "home-updates-detail");

    let queued = upgrade_queued(context.changes);
    let queue = if queued {
        "home-unqueue-update"
    } else {
        "home-queue-update"
    };

    let queue = i18n::text(&ctx, queue);
    ActionRow::new(icons::SYSTEM_SOFTWARE_UPDATE, &title)
        .detail(&detail)
        .show_with_body(
            ui,
            |ui| {
                ui.horizontal_wrapped(|ui| {
                    if text_button(ui, &queue, &queue).clicked() {
                        let wish = toolbox_plan::Toggle::from_on(!queued);
                        context.commands.send(HomeCommand::QueueUpgrade(wish));
                    }

                    show_packages(page, ui);
                });
            },
            |ui| {
                run_button(
                    ui,
                    context,
                    "home-update-now",
                    RunNow::UpgradeSystem,
                    ButtonKind::Primary,
                );
            },
        );
}

pub(super) fn aur(
    page: &mut HomePage,
    ui: &mut Ui,
    context: &PageContext<'_>,
    overview: &Overview<'_>,
) {
    let ctx = ui.ctx().clone();
    let count = overview.aur_updates;
    let title = i18n::text_with(&ctx, "home-aur-updates", &[("count", Arg::from(count))]);
    let detail = i18n::text(&ctx, "home-aur-detail");
    ActionRow::new(icons::PACKAGE, &title)
        .detail(&detail)
        .show_with_body(
            ui,
            |ui| show_packages(page, ui),
            |ui| aur_button(ui, context),
        );
}

/// While the build orders of the upgrade are read, the button says so and
/// cannot be pressed again.
fn aur_button(ui: &mut Ui, context: &PageContext<'_>) {
    let ctx = ui.ctx().clone();
    let reading = context.service::<Packages>().reading_upgrade();
    let id = if reading {
        "common-reading"
    } else {
        "home-aur-update"
    };

    let text = i18n::text(&ctx, id);
    let pressed = ui
        .enabled_ui(!context.busy && !reading, |ui| {
            PillButton::new(&text, ButtonKind::Soft).runs_now().show(ui)
        })
        .inner;

    if pressed.clicked() {
        context
            .commands
            .send(HomeCommand::RunNow(RunNow::AurUpgrade));
    }
}

fn show_packages(page: &mut HomePage, ui: &mut Ui) {
    let text = i18n::text(ui.ctx(), "home-show-packages");
    if text_button(ui, &text, &text).clicked() {
        page.updates_open = true;
    }
}

pub(super) fn stale(ui: &mut Ui, context: &PageContext<'_>) {
    run_row(
        ui,
        context,
        icons::CHRONOMETER,
        ["home-stale", "home-stale-detail", "home-update-now"],
        RunNow::UpgradeSystem,
    );
}

/// Review opens the dialog that compares and queues them. meld, through
/// the script Maintenance runs, stays in the menu while it is installed.
pub(super) fn merges(
    page: &mut HomePage,
    ui: &mut Ui,
    context: &PageContext<'_>,
    overview: &Overview<'_>,
) {
    let ctx = ui.ctx().clone();
    let title = i18n::text(&ctx, "home-merges");
    let meld = installed(
        context.service::<Home>().tools(),
        PageTool::Program(Tool::MergePacdiff),
    );

    let files: Vec<String> = overview
        .merges
        .iter()
        .map(|file| {
            let name = file.display().to_string();
            if is_queued(context.changes, file) {
                let args = [("file", Arg::from(&name))];
                i18n::text_with(&ctx, "home-merges-queued-file", &args).into_owned()
            } else {
                name
            }
        })
        .collect();

    ActionRow::new(icons::VCS_DIFF, &title)
        .detail(&files.join("\n"))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                if meld {
                    more(ui, &title, |ui| {
                        if item(ui, "home-merges-meld", !context.busy) {
                            context
                                .commands
                                .send(MaintenanceCommand::OpenTool(PageTool::Program(
                                    Tool::MergePacdiff,
                                )));
                        }
                    });
                }

                let review = i18n::text(&ctx, "home-merges-review");
                if PillButton::new(&review, ButtonKind::Soft)
                    .show(ui)
                    .clicked()
                {
                    crate::pages::merges::open(&mut page.merges, context);
                }
            });
        });
}

pub(super) fn health(
    ui: &mut Ui,
    context: &PageContext<'_>,
    overview: &Overview<'_>,
    level: HealthLevel,
) {
    let ctx = ui.ctx().clone();
    let (title, icon) = if level >= HealthLevel::High {
        ("home-health-errors", icons::colour::DIALOG_ERROR)
    } else {
        ("home-health-warnings", icons::colour::DIALOG_WARNING)
    };

    let detail = overview.health_messages.join("\n");
    ActionRow::new(icon, &i18n::text(&ctx, title))
        .detail(&detail)
        .show(ui, |ui| {
            let (id, run) = if overview.health_fixable {
                ("home-health-fix", RunNow::HealthFix)
            } else {
                ("home-health-check", RunNow::HealthCheck)
            };

            run_button(ui, context, id, run, ButtonKind::Soft);
        });
}

/// A restart in the middle of pacman can leave the system unbootable, so
/// it waits for the running plan.
pub(super) fn restart(page: &mut HomePage, ui: &mut Ui, context: &PageContext<'_>) {
    let ctx = ui.ctx().clone();
    let title = i18n::text(&ctx, "home-restart");
    let detail = i18n::text(&ctx, "home-restart-detail");
    ActionRow::new(icons::SYSTEM_REBOOT, &title)
        .detail(&detail)
        .show(ui, |ui| {
            let restart = i18n::text(&ctx, "home-restart-button");
            let pressed = ui
                .enabled_ui(!context.busy, |ui| {
                    PillButton::new(&restart, ButtonKind::Soft)
                        .runs_now()
                        .show(ui)
                })
                .inner;

            if pressed.clicked() {
                page.asking_to_restart = true;
            }
        });
}

pub(super) fn disk(ui: &mut Ui, context: &PageContext<'_>) {
    let ctx = ui.ctx().clone();
    let title = i18n::text(&ctx, "home-disk");
    let detail = i18n::text(&ctx, "home-disk-detail");
    ActionRow::new(icons::colour::DIALOG_WARNING, &title)
        .detail(&detail)
        .show(ui, |ui| {
            let open = i18n::text(&ctx, "home-disk-button");
            if PillButton::new(&open, ButtonKind::Soft).show(ui).clicked() {
                context
                    .commands
                    .send(UiCommand::Navigate(PageId::Maintenance));
            }
        });
}

/// The units' names are systemd's words, shown as they are.
pub(super) fn services(ui: &mut Ui, context: &PageContext<'_>, overview: &Overview<'_>) {
    let ctx = ui.ctx().clone();
    let count = overview.machine.failed_units.len();
    let title = i18n::text_with(&ctx, "home-services", &[("count", Arg::from(count))]);
    let units: Vec<&str> = overview
        .machine
        .failed_units
        .iter()
        .map(UnitName::as_str)
        .collect();

    ActionRow::new(icons::colour::DIALOG_ERROR, &title)
        .detail(&units.join("\n"))
        .show(ui, |ui| {
            let open = i18n::text(&ctx, "home-services-button");
            if PillButton::new(&open, ButtonKind::Soft).show(ui).clicked() {
                context.commands.send(Reveal::FailedServices);
            }
        });
}

/// Queues removing the orphans and cleaning the cache together, or takes
/// both back, so they wait for the review like on Maintenance. Without an
/// orphan only the cache is queued.
pub(super) fn cleanup(ui: &mut Ui, context: &PageContext<'_>, overview: &Overview<'_>) {
    let ctx = ui.ctx().clone();
    let title = i18n::text(&ctx, "home-cleanup");
    let orphans = overview.machine.orphans;
    let cache = i18n::size(&ctx, overview.machine.package_cache);
    let detail = i18n::text_with(
        &ctx,
        cleanup_detail_id(orphans),
        &[
            ("orphans", Arg::from(orphans)),
            ("cache", Arg::from(&cache)),
        ],
    );

    let queued = cleanup_queued(context.changes);

    ActionRow::new(icons::EDIT_CLEAR_ALL, &title)
        .detail(&detail)
        .show(ui, |ui| {
            let id = if queued {
                "home-cleanup-unqueue"
            } else {
                "home-cleanup-queue"
            };

            if PillButton::new(&i18n::text(&ctx, id), ButtonKind::Soft)
                .show(ui)
                .clicked()
            {
                let facts = context.home.facts.and_then(Loadable::get);
                let needless = |operation: Operation| {
                    facts.is_some_and(|facts| operation.needless(leftovers(facts)))
                };

                for operation in CLEANUP_OPERATIONS
                    .into_iter()
                    .filter(|operation| queued || !needless(*operation))
                {
                    context.commands.send(MaintenanceCommand::Queue {
                        operation,
                        on: toolbox_plan::Toggle::from_on(!queued),
                    });
                }
            }
        });
}
