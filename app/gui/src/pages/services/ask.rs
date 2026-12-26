//! The question before stopping, restarting, disabling or masking a unit
//! the session lives on: the display manager, the network, polkit, D-Bus
//! or logind.

use egui::{Context, Id};
use toolbox_gui_kit::icons::{self, Icon};
use toolbox_gui_kit::widgets::{Pending, Question, question};
use toolbox_plan::{Toggle, UnitName, UnitOperation, UnitScope};

use crate::command::{CommandSender, ServiceCommand};
use crate::i18n;
use crate::i18n::Arg;

/// What waits for the answer.
#[derive(Clone, Debug)]
pub enum Asked {
    Control(UnitScope, UnitName, UnitOperation),
    Mask(UnitScope, UnitName),
    /// Switching its start at boot off, which stops it too.
    Disable(UnitScope, UnitName),
}

impl Asked {
    const fn unit(&self) -> &UnitName {
        match self {
            Self::Control(_, unit, _) | Self::Mask(_, unit) | Self::Disable(_, unit) => unit,
        }
    }

    const fn verb(&self) -> &'static str {
        match self {
            Self::Control(_, _, operation) => super::texts::operation(*operation),
            Self::Mask(..) => "services-mask",
            Self::Disable(..) => "services-disable",
        }
    }

    /// The icon of the row button that asks, so the answer wears the same
    /// picture as the action.
    pub(super) const fn icon(&self) -> Icon {
        match self {
            Self::Control(_, _, operation) => super::unit_row::operation_icon(*operation),
            Self::Mask(..) => icons::OBJECT_LOCKED,
            Self::Disable(..) => super::unit_row::operation_icon(UnitOperation::Stop),
        }
    }

    fn command(self) -> ServiceCommand {
        match self {
            Self::Control(scope, unit, operation) => ServiceCommand::Control {
                scope,
                unit,
                operation,
            },
            Self::Mask(scope, unit) => ServiceCommand::Mask {
                scope,
                unit,
                on: Toggle::On,
            },
            Self::Disable(scope, unit) => ServiceCommand::Enable {
                scope,
                unit,
                on: Toggle::Off,
            },
        }
    }
}

fn asking() -> Pending<Asked> {
    Pending::new(Id::unique("toolbox_gui::services::ask"))
}

/// Drops an open question, as when the page is left.
pub fn forget(ctx: &Context) {
    asking().release(ctx);
}

/// Holds `asked` until the page asks about it.
pub fn hold(ctx: &Context, asked: Asked) {
    asking().hold(ctx, asked);
}

/// The open question, if any. The answer sends the change or drops it.
pub fn show(ctx: &Context, commands: &CommandSender) {
    let Some(asked) = asking().get(ctx) else {
        return;
    };

    let unit = asked.unit().as_str().to_owned();
    let verb = i18n::text(ctx, asked.verb());
    let title = i18n::text_with(
        ctx,
        "services-ask-title",
        &[("verb", Arg::from(&verb)), ("unit", Arg::from(&unit))],
    );

    let close = i18n::text(ctx, "dialog-close");

    let why = i18n::text_with(
        ctx,
        "services-ask-why",
        &[("count", Arg::Count(1)), ("unit", Arg::from(&unit))],
    );

    let cancel = i18n::text(ctx, "common-cancel");
    let texts = Question {
        icon: Some(asked.icon()),
        ..Question::danger(&title, &close, &why, &cancel, &verb)
    };

    let answer = question(ctx, asking().dialog(), texts);
    if answer.is_confirmed() {
        commands.send(asked.command());
    }

    if answer.is_done() {
        asking().release(ctx);
    }
}
