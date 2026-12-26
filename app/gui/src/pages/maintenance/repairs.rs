//! The Repairs tab: repairs that run in the Console, where they can ask
//! their questions. A repair whose program is missing stays listed but
//! greyed out, so the banner's install shows what it unlocks. A repair
//! that reinstalls packages or throws away what the user had asks first.

use egui::{Id, Ui};
use toolbox_core::features::maintenance::Operation;
use toolbox_core::features::maintenance::page::{Repair, RepairRow, missing};
use toolbox_gui_kit::UiExt as _;
use toolbox_gui_kit::fonts::{SMALL, Weight};
use toolbox_gui_kit::icons::{self, Icon};
use toolbox_gui_kit::widgets::{
    ButtonKind, PillButton, Place, Question, Tone, banner, card, card_row, no_banner, question,
    rich,
};
use toolbox_plan::{PackageName, RemoteAction};

use super::row;
use crate::command::MaintenanceCommand;
use crate::i18n;
use crate::i18n::Arg;
use crate::pages::PageContext;
use crate::pages::rows::{action_name, intro};

/// The task whose question is open. Common tasks and repairs share the
/// dialog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    Operation(Operation),
    Repair(Repair),
}

impl Asked {
    const fn text_id(self) -> &'static str {
        match self {
            Self::Operation(operation) => operation.text_id(),
            Self::Repair(repair) => repair.text_id(),
        }
    }

    const fn answer_id(self) -> Option<&'static str> {
        match self {
            Self::Operation(operation) => operation.answer_id(),
            Self::Repair(repair) => repair.answer_id(),
        }
    }

    const fn question_id(self) -> Option<&'static str> {
        match self {
            Self::Operation(operation) => operation.question_id(),
            Self::Repair(repair) => repair.question_id(),
        }
    }

    const fn command(self) -> MaintenanceCommand {
        match self {
            Self::Operation(operation) => MaintenanceCommand::RunOperation(operation),
            Self::Repair(repair) => MaintenanceCommand::RunRepair(repair),
        }
    }

    const fn asks_first(self) -> bool {
        match self {
            Self::Operation(operation) => operation.asks_first(),
            Self::Repair(repair) => repair.asks_first(),
        }
    }

    pub(super) fn start(self, context: &PageContext<'_>, asking: &mut Option<Self>) {
        if self.asks_first() {
            *asking = Some(self);
        } else {
            context.commands.send(self.command());
        }
    }
}

pub fn show(ui: &mut Ui, context: &PageContext<'_>, asking: &mut Option<Asked>) {
    intro(ui, "maintenance-repairs", "maintenance-repairs-detail");
    let Some(programs) = context.home.programs else {
        super::waiting(ui, context, "maintenance-repairs", Repair::all().count());
        return;
    };

    missing_banner(ui, context, &programs.repairs);

    card(ui, |ui| {
        for (index, repair) in programs.repairs.iter().enumerate() {
            card_row(ui, Place::at(index), |ui| {
                if repair_row(ui, context, repair) {
                    Asked::Repair(repair.repair).start(context, asking);
                }
            });
        }
    });

    if let Some(asked) = *asking {
        ask(ui.ctx(), context, asked, asking);
    }
}

/// One banner for every package the greyed repairs need, so one install
/// unlocks them all.
fn missing_banner(ui: &mut Ui, context: &PageContext<'_>, rows: &[RepairRow]) {
    let wanted = missing(rows);
    if wanted.is_empty() {
        no_banner(ui);
        return;
    }

    let names: Vec<&str> = wanted.into_iter().map(PackageName::as_str).collect();
    let packages = names.join(", ");
    let count = names.len();
    let args = [
        ("packages", Arg::from(packages.as_str())),
        ("count", Arg::from(count)),
    ];

    let text = i18n::text_with(ui.ctx(), "maintenance-repairs-missing", &args);

    let install = i18n::text_with(ui.ctx(), "maintenance-install-missing", &args);
    let action = (!context.busy).then_some(&*install);
    if banner(ui, Tone::Neutral, &text, action.as_slice()).value == Some(0) {
        context.commands.send(MaintenanceCommand::InstallMissing);
    }

    ui.add_space(ui.tokens().sizes.card_gap);
}

/// Returns whether its Run was clicked.
fn repair_row(ui: &mut Ui, context: &PageContext<'_>, repair: &RepairRow) -> bool {
    let detail = i18n::text(ui.ctx(), repair.repair.detail_id());
    let mut clicked = false;

    // The whole row greys, icon and words too, not its button alone.
    ui.enabled_ui(repair.available, |ui| {
        row(
            ui,
            repair_icon(repair.repair),
            repair.repair.text_id(),
            &detail,
            |ui| {
                if !repair.available {
                    let needs = i18n::text_with(
                        ui.ctx(),
                        "maintenance-repair-needs",
                        &[("package", Arg::from(repair.needs.as_str()))],
                    );

                    let sizes = ui.tokens().sizes;
                    let secondary = ui.tokens().secondary;
                    ui.label(rich(ui, &needs, Weight::Plain, SMALL, secondary));
                    ui.add_space(sizes.text_to_control - sizes.control_gap);
                }

                let run = if repair.repair.asks_first() {
                    "maintenance-run-ask"
                } else {
                    "maintenance-run"
                };

                let text = i18n::text(ui.ctx(), run);
                let title = i18n::text(ui.ctx(), repair.repair.text_id());

                // Inside the greyed row a second disable would fade it twice.
                let button = if repair.available && context.busy {
                    ui.enabled_ui(false, |ui| {
                        PillButton::new(&text, ButtonKind::Soft).runs_now().show(ui)
                    })
                    .inner
                } else {
                    PillButton::new(&text, ButtonKind::Soft).runs_now().show(ui)
                };

                clicked = button
                    .accessible_name(action_name(ui.ctx(), &text, &title))
                    .clicked();
            },
        );
    });

    clicked
}

/// The question before the task `asked`, which says what is lost. Its
/// name is the Danger button, so the answer repeats what runs.
pub(super) fn ask(
    ctx: &egui::Context,
    context: &PageContext<'_>,
    asked: Asked,
    asking: &mut Option<Asked>,
) {
    let id = asked.answer_id().unwrap_or_else(|| asked.text_id());

    let name = i18n::text(ctx, id);
    let title = i18n::text_with(
        ctx,
        "maintenance-repair-question",
        &[("repair", Arg::from(&name))],
    );

    let close = i18n::text(ctx, "dialog-close");

    let body = asked
        .question_id()
        .map(|question| i18n::text(ctx, question))
        .unwrap_or_default();

    let cancel = i18n::text(ctx, "common-cancel");
    let texts = Question {
        icon: Some(icons::SYSTEM_RUN),
        ..Question::danger(&title, &close, &body, &cancel, &name)
    };

    let asked_now = question(ctx, Id::unique("toolbox_gui::maintenance::repair"), texts);
    if asked_now.is_confirmed() {
        context.commands.send(asked.command());
    }

    if asked_now.is_done() {
        *asking = None;
    }
}

const fn repair_icon(repair: Repair) -> Icon {
    match repair {
        Repair::HealthCheck => icons::VIEW_TASK,
        Repair::HealthFix => icons::GAMES_HINT,
        Repair::Remote(RemoteAction::Fix) => icons::CONFIGURE,
        Repair::Remote(RemoteAction::Keyring) => icons::SECURITY_HIGH,
        Repair::Remote(RemoteAction::FullFix) => icons::RUN_BUILD,
        Repair::Remote(RemoteAction::ResetAudio) => icons::AUDIO_VOLUME_HIGH,
        Repair::Remote(RemoteAction::ResetSnapper) => icons::DOCUMENT_REVERT,
        Repair::Remote(RemoteAction::Reinstall) => icons::RUN_INSTALL,
    }
}
