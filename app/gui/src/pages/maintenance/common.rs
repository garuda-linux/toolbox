use core::time::Duration;
use std::borrow::Cow;

use egui::Ui;
use toolbox_core::features::maintenance::page::{OperationRow, PageTool, ToolRow, operations};
use toolbox_core::features::maintenance::{Operation, Tool};
use toolbox_gui_kit::icons::{self, Icon};
use toolbox_gui_kit::widgets::{
    ActionRow, ButtonKind, PillButton, Place, Tone, card, card_row, loading_label, pill_width,
};
use toolbox_gui_kit::{Loadable, UiExt as _};
use toolbox_plan::VariantArray as _;
use toolbox_services::home::leftovers;

use super::repairs::Asked;
use crate::command::MaintenanceCommand;
use crate::i18n;
use crate::i18n::Arg;
use crate::maintenance::Maintenance;
use crate::pages::PageContext;
use crate::pages::merges::{self, MergeDialog};
use crate::pages::rows::more::{item, more};
use crate::pages::rows::{action_name, intro};

/// The id of the text and the title of the row it belongs to.
#[derive(Clone, Copy, Debug)]
struct ToolButton<'a> {
    id: &'a str,
    row: &'a str,
}

pub fn show(
    ui: &mut Ui,
    context: &PageContext<'_>,
    asking: &mut Option<Asked>,
    merges: &mut Option<MergeDialog>,
) {
    intro(
        ui,
        "maintenance-operations",
        "maintenance-operations-detail",
    );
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
    intro(ui, "maintenance-tools", "maintenance-tools-detail");
    let Some(programs) = context.home.programs else {
        super::waiting(ui, context, "maintenance-tools", Tool::VARIANTS.len() + 1);
        return;
    };

    let tool_width = tool_width(ui);
    card(ui, |ui| {
        for (index, tool) in programs.tools.iter().enumerate() {
            card_row(ui, Place::at(index), |ui| {
                if tool.tool == PageTool::Program(Tool::MergePacdiff) {
                    merge_row(ui, context, tool, tool_width, merges);
                } else {
                    tool_row(ui, context, tool, tool_width);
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
    let mut detail = i18n::text(&ctx, operation.operation.detail_id());
    let needless = needless(&ctx, context, operation.operation);
    if let Some(why) = &needless {
        detail.to_mut().push('\n');
        detail.to_mut().push_str(why);
    }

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

            let text = i18n::text(&ctx, "maintenance-run-now");
            let ready = !context.busy && needless.is_none();
            let run = ui.enabled_ui(ready, |ui| PillButton::new(&text, kind).runs_now().show(ui));
            let button = run.inner.accessible_name(action_name(&ctx, &text, &title));
            if let Some(why) = &needless {
                ctx.accesskit_node_builder(button.id, |node| node.set_description(&**why));
            }

            if button.clicked() {
                Asked::Operation(operation.operation).start(context, asking);
            }
        });
}

/// Why the system gives `operation` nothing to do, as far as it was read.
fn needless(
    ctx: &egui::Context,
    context: &PageContext<'_>,
    operation: Operation,
) -> Option<Cow<'static, str>> {
    let facts = context.home.facts.and_then(Loadable::get)?;

    operation
        .needless(leftovers(facts))
        .then(|| operation.needless_id())
        .flatten()
        .map(|id| i18n::text(ctx, id))
}

/// Open shows the app's own merge dialog, which needs no other program.
/// meld, through Garuda's script in a terminal, stays in the row's menu
/// while it is installed.
fn merge_row(
    ui: &mut Ui,
    context: &PageContext<'_>,
    tool: &ToolRow,
    button_width: f32,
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
            let name = action_name(&ctx, &open, &title);

            let button = PillButton::new(&open, ButtonKind::Soft)
                .at_least(button_width)
                .show(ui);

            if button.accessible_name(name).clicked() {
                merges::open(merges, context);
            }
        });
}

/// A missing tool says so below its own detail, and its button installs
/// it first.
fn tool_row(ui: &mut Ui, context: &PageContext<'_>, tool: &ToolRow, button_width: f32) {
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

    let title = i18n::text(&ctx, id);
    let button = ToolButton {
        id: if tool.installed {
            "maintenance-open"
        } else {
            "maintenance-install-open"
        },
        row: &title,
    };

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
                let time = ranking_clock(ui, context);
                let time = [("time", Arg::from(&time))];

                loading_label(
                    ui,
                    &i18n::text_with(&ctx, "maintenance-ranking-progress", &time),
                );
                let stop = i18n::text(&ctx, "maintenance-ranking-cancel");
                if PillButton::new(&stop, ButtonKind::Soft).show(ui).clicked() {
                    context.commands.send(MaintenanceCommand::CancelRanking);
                }
            });
            return;
        }

        if tool_button(ui, context, button, button_width) {
            context
                .commands
                .send(MaintenanceCommand::OpenTool(tool.tool));
        }
    });
}

fn tool_button(
    ui: &mut Ui,
    context: &PageContext<'_>,
    ToolButton { id, row }: ToolButton<'_>,
    width: f32,
) -> bool {
    let text = i18n::text(ui.ctx(), id);
    let name = action_name(ui.ctx(), &text, row);
    ui.enabled_ui(!context.busy, |ui| {
        PillButton::new(&text, ButtonKind::Soft)
            .at_least(width)
            .show(ui)
    })
    .inner
    .accessible_name(name)
    .clicked()
}

/// How long the ranking has run, as "m:ss". The clock asks for the frame
/// of its next second, as less motion stills the dots beside it.
fn ranking_clock(ui: &Ui, context: &PageContext<'_>) -> String {
    let elapsed = context
        .service::<Maintenance>()
        .ranking_elapsed()
        .unwrap_or_default();

    let into_second = Duration::from_nanos(elapsed.subsec_nanos().into());
    ui.ctx()
        .request_repaint_after(Duration::from_secs(1).saturating_sub(into_second));

    let seconds = elapsed.as_secs();
    format!("{}:{:02}", seconds / 60, seconds % 60)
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
