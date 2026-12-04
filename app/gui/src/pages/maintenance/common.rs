use egui::Ui;
use toolbox_core::features::maintenance::page::{OperationRow, PageTool, ToolRow, operations};
use toolbox_core::features::maintenance::{Operation, Tool};
use toolbox_gui_kit::UiExt as _;
use toolbox_gui_kit::icons::{self, Icon};
use toolbox_gui_kit::widgets::{
    ActionRow, ButtonKind, Place, Tone, card, card_row, loading_label, pill_button,
    pill_button_at_least, pill_width, run_now_button,
};
use toolbox_plan::VariantArray as _;

use super::repairs::Asked;
use super::{heading, plan_button_at_least};
use crate::command::MaintenanceCommand;
use crate::i18n;
use crate::i18n::Arg;
use crate::maintenance::Maintenance;
use crate::pages::PageContext;
use crate::pages::merges::{self, MergeDialog};
use crate::pages::rows::more::{item, more};

pub fn show(
    ui: &mut Ui,
    context: &PageContext<'_>,
    (asking, merges): (&mut Option<Asked>, &mut Option<MergeDialog>),
) {
    heading(ui, "maintenance-operations");
    let rows = operations(context.changes);
    card(ui, |ui| {
        for (index, operation) in rows.iter().enumerate() {
            card_row(ui, Place::at(index), |ui| {
                operation_row(ui, context, operation, asking);
            });
        }
    });

    if let Some(asked) = *asking {
        super::repairs::ask(ui.ctx(), context, asked, asking);
    }

    ui.add_space(ui.tokens().sizes.section_gap);
    heading(ui, "maintenance-tools");
    let Some(programs) = context.home.programs else {
        super::waiting(ui, "maintenance-tools", Tool::VARIANTS.len() + 1);
        return;
    };

    let tool_width = tool_width(ui);
    card(ui, |ui| {
        for (index, tool) in programs.tools.iter().enumerate() {
            card_row(ui, Place::at(index), |ui| {
                if tool.tool == PageTool::Program(Tool::MergePacdiff) {
                    merge_row(ui, context, (tool, tool_width), merges);
                } else {
                    tool_row(ui, context, (tool, tool_width));
                }
            });
        }
    });
}

fn operation_row(
    ui: &mut Ui,
    context: &PageContext<'_>,
    operation: &OperationRow,
    asking: &mut Option<Asked>,
) {
    let ctx = ui.ctx().clone();
    let detail = i18n::text(&ctx, operation.operation.detail_id());
    let title = i18n::text(&ctx, operation.operation.text_id());
    let queued = if operation.queued {
        i18n::text(&ctx, "maintenance-queued")
    } else {
        "".into()
    };

    ActionRow::new(operation_icon(operation.operation), &title)
        .detail(&detail)
        .queued(&queued)
        .show(ui, |ui| {
            let queue = if operation.queued {
                "maintenance-unqueue"
            } else {
                operation.operation.queue_id()
            };

            more(ui, &title, |ui| {
                if item(ui, queue, !context.busy) {
                    context.commands.send(MaintenanceCommand::Queue {
                        operation: operation.operation,
                        on: toolbox_plan::Toggle::from_on(!operation.queued),
                    });
                }
            });

            let kind = if operation.operation == Operation::UpgradeSystem {
                ButtonKind::Primary
            } else {
                ButtonKind::Soft
            };

            let run = i18n::text(&ctx, "maintenance-run-now");
            let run = ui.enabled_ui(!context.busy, |ui| run_now_button(ui, &run, kind));
            if run.inner.clicked() {
                Asked::Operation(operation.operation).start(context, asking);
            }
        });
}

/// Open shows the app's own merge dialog, which needs no other program.
/// meld, through Garuda's script in a terminal, stays in the row's menu
/// while it is installed.
fn merge_row(
    ui: &mut Ui,
    context: &PageContext<'_>,
    (tool, button_width): (&ToolRow, f32),
    merges: &mut Option<MergeDialog>,
) {
    let ctx = ui.ctx().clone();
    let id = tool.tool.text_id();
    let title = i18n::text(&ctx, id);
    let detail = i18n::text(&ctx, &format!("{id}-detail"));
    ActionRow::new(tool_icon(tool.tool), &title)
        .detail(&detail)
        .show(ui, |ui| {
            if tool.installed {
                more(ui, &title, |ui| {
                    if item(ui, "home-merges-meld", !context.busy) {
                        context
                            .commands
                            .send(MaintenanceCommand::OpenTool(tool.tool));
                    }
                });
            }

            let open = i18n::text(&ctx, "maintenance-open");
            let name = i18n::text_with(
                &ctx,
                "maintenance-open-named",
                &[("name", Arg::from(&title))],
            );

            let button = pill_button_at_least(ui, &open, ButtonKind::Soft, button_width);
            if button.accessible_name(name).clicked() {
                merges::open(merges, context);
            }
        });
}

/// A missing tool says so below its own detail, and its button installs
/// it first.
fn tool_row(ui: &mut Ui, context: &PageContext<'_>, (tool, button_width): (&ToolRow, f32)) {
    let ctx = ui.ctx().clone();
    let id = tool.tool.text_id();
    let mut detail = i18n::text(&ctx, &format!("{id}-detail"));
    let mirrors = tool.tool == PageTool::ChaoticMirrors;
    let ranking = mirrors && context.service::<Maintenance>().ranking();
    let note = if ranking {
        Some("maintenance-ranking")
    } else if tool.installed {
        None
    } else if mirrors {
        Some("maintenance-ranker-missing")
    } else {
        Some("maintenance-tool-missing")
    };

    if let Some(note) = note {
        detail.to_mut().push('\n');
        detail.to_mut().push_str(&i18n::text(&ctx, note));
    }

    let button = if tool.installed {
        "maintenance-open"
    } else {
        "maintenance-install-open"
    };

    let title = i18n::text(&ctx, id);
    let words = ActionRow::new(tool_icon(tool.tool), &title).detail(&detail);
    let not_installed = i18n::text(&ctx, "maintenance-not-installed");
    let words = if tool.installed {
        words
    } else {
        words.status(&not_installed, Tone::Neutral)
    };

    words.show(ui, |ui| {
        // The ranking takes minutes, so the row shows it runs where its
        // button was.
        if ranking {
            ui.horizontal(|ui| {
                let elapsed = context
                    .service::<Maintenance>()
                    .ranking_elapsed()
                    .unwrap_or_default()
                    .as_secs();

                let time = format!("{}:{:02}", elapsed / 60, elapsed % 60);
                let time = [("time", Arg::from(&time))];

                loading_label(
                    ui,
                    &i18n::text_with(&ctx, "maintenance-ranking-progress", &time),
                );
                let stop = i18n::text(&ctx, "maintenance-ranking-cancel");
                if pill_button(ui, &stop, ButtonKind::Soft).clicked() {
                    context.commands.send(MaintenanceCommand::CancelRanking);
                }
            });
            return;
        }

        if plan_button_at_least(ui, context, button, ButtonKind::Soft, button_width) {
            context
                .commands
                .send(MaintenanceCommand::OpenTool(tool.tool));
        }
    });
}

const fn operation_icon(operation: Operation) -> Icon {
    match operation {
        Operation::UpgradeSystem => icons::SYSTEM_SOFTWARE_UPDATE,
        Operation::RemoveOrphans => icons::VIEW_LIST_DETAILS,
        Operation::CleanPackageCache => icons::EDIT_CLEAR_ALL,
        Operation::RefreshKeyring => icons::SECURITY_HIGH,
        Operation::RemoveDatabaseLock => icons::DOCUMENT_REVERT,
    }
}

const fn tool_icon(tool: PageTool) -> Icon {
    match tool {
        PageTool::Program(Tool::ArchMirrors) => icons::NETWORK_WIRED,
        PageTool::ChaoticMirrors => icons::NETWORK_CONNECT,
        PageTool::Program(Tool::BtrfsAssistant) => icons::COMPUTER,
        PageTool::Program(Tool::EditRepositories) => icons::DOCUMENT_PROPERTIES,
        PageTool::Program(Tool::MergePacdiff) => icons::VCS_DIFF,
    }
}

/// The wider of the Open and the Install and open labels, so the tools' buttons
/// share one column.
fn tool_width(ui: &Ui) -> f32 {
    ["maintenance-open", "maintenance-install-open"]
        .into_iter()
        .map(|id| pill_width(ui, &i18n::text(ui.ctx(), id)))
        .fold(0.0_f32, f32::max)
}
