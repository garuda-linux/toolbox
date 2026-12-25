//! The way from a service that did not start to its log.

use egui::Ui;
use toolbox_gui_kit::UiExt as _;
use toolbox_gui_kit::widgets::{Tone, banner};

use crate::command::{CommandSender, ServiceCommand};
use crate::console::Console;
use crate::i18n::{self, Arg};

pub(super) fn offer(ui: &mut Ui, console: &Console, commands: &CommandSender) {
    if console.running() {
        return;
    }

    let Some((unit, scope)) = console.failed_unit() else {
        return;
    };

    let name = [("unit", Arg::from(unit.as_str()))];
    let text = i18n::text_with(ui.ctx(), "console-unit-log", &name);
    let show = i18n::text(ui.ctx(), "row-show-logs");
    let pressed = banner(ui, Tone::Warning, &text, &[&show]).value.is_some();
    ui.add_space(ui.tokens().sizes.control_gap);
    if pressed {
        commands.send(ServiceCommand::Logs {
            scope,
            unit: unit.clone(),
        });
    }
}
