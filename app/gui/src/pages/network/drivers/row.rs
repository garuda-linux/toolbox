//! One driver's row: its name and state, the ⋮ menu with the blacklist and
//! the button that loads or unloads it.

use std::borrow::Cow;

use egui::{Label, Ui};
use toolbox_core::features::network::{DriverDetail, DriverRow, switches_drivers};
use toolbox_gui_kit::fonts::{BODY, SMALL, Weight};
use toolbox_gui_kit::widgets::{
    ButtonKind, RowState, Tone, Wrap, named_pill_button, rich, row_menu, split_row, status_dot,
    title_line,
};
use toolbox_gui_kit::{UiExt as _, tokens};
use toolbox_plan::Toggle;

use super::{CONTROLS_WIDTH, kind_id, state_id, unload};
use crate::command::{DriverAction, NetworkCommand};
use crate::i18n;
use crate::i18n::Arg;
use crate::pages::PageContext;
use crate::pages::rows::action_name;
use crate::pages::rows::more::item;

pub(super) fn show(
    ui: &mut Ui,
    context: &PageContext<'_>,
    (driver, state): (&DriverRow, &RowState),
) {
    let ctx = ui.ctx().clone();
    let tokens = tokens::current(&ctx);
    split_row(
        ui,
        CONTROLS_WIDTH,
        |ui| {
            title_line(ui, Wrap::OneLine, |ui| {
                let name = rich(
                    ui,
                    driver.name.as_str(),
                    Weight::SemiBold,
                    BODY,
                    tokens.text,
                );

                ui.add(Label::new(name).truncate());

                let blacklisted = driver.own || !driver.other_files.is_empty();
                let word = if driver.loaded() && blacklisted {
                    "network-driver-loaded-blacklisted"
                } else {
                    state_id(driver.state)
                };

                let tone = if driver.loaded() {
                    Tone::Success
                } else {
                    Tone::Neutral
                };

                status_dot(ui, &i18n::text(&ctx, word), tone);

                // A kind is no state, so it gets no dot.
                let kind = i18n::text(&ctx, kind_id(driver.category));
                ui.label(rich(ui, &kind, Weight::Regular, SMALL, tokens.secondary));
            });

            // An empty line would hold the name above its button.
            let detail = detail(&ctx, driver);
            if !detail.is_empty() {
                ui.add(
                    Label::new(rich(ui, &detail, Weight::Regular, SMALL, tokens.secondary))
                        .truncate(),
                );
            }
        },
        |ui| buttons(ui, context, (driver, state)),
    );
}

/// The queued change, else the other files that blacklist the driver.
fn detail(ctx: &egui::Context, driver: &DriverRow) -> Cow<'static, str> {
    match driver.detail() {
        Some(DriverDetail::Queued(Toggle::On)) => i18n::text(ctx, "network-driver-queued-on"),
        Some(DriverDetail::Queued(Toggle::Off)) => i18n::text(ctx, "network-driver-queued-off"),
        Some(DriverDetail::OtherFiles(files)) => i18n::text_with(
            ctx,
            "network-driver-other-files",
            &[("files", Arg::from(&toolbox_text::joined(files)))],
        ),
        None => Cow::default(),
    }
}

/// Load or Unload, which run at once, and the blacklist, which queues, in
/// the ⋮ menu.
fn buttons(ui: &mut Ui, context: &PageContext<'_>, (driver, state): (&DriverRow, &RowState)) {
    if let Some(action) = driver.blacklist_action() {
        let name = [("name", Arg::from(driver.name.as_str()))];
        let more = i18n::text_with(ui.ctx(), "row-more", &name);
        row_menu(ui, state, &more, |ui| {
            if item(ui, action.text_id, true) {
                context.commands.send(NetworkCommand::Blacklist {
                    module: driver.name.clone(),
                    on: action.wish,
                });
            }
        });
    }

    if switches_drivers(context.snapshot) {
        load_button(ui, context, (driver, state));
    }
}

/// A click on the button or `Space` on the focused row, but no click beside
/// the button.
fn load_button(ui: &mut Ui, context: &PageContext<'_>, (driver, state): (&DriverRow, &RowState)) {
    let ctx = ui.ctx().clone();
    let load = if driver.loaded() {
        "network-driver-unload-ask"
    } else {
        "network-driver-load"
    };

    let text = i18n::text(&ctx, load);
    let name = action_name(&ctx, &text, driver.name.as_str());
    let button = ui
        .enabled_ui(!context.busy, |ui| {
            named_pill_button(ui, &text, ButtonKind::Soft, &name)
        })
        .inner;

    let asked = state.pressed() && !context.busy;
    if !button.clicked() && !asked {
        return;
    }

    if driver.loaded() {
        unload::ask(&ctx, &driver.name);
    } else {
        context.commands.send(NetworkCommand::LoadDriver {
            module: driver.name.clone(),
            action: DriverAction::Load,
        });
    }
}
