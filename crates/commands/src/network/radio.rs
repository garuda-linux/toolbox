//! The radio switches, as the user through rfkill.

use std::sync::Arc;

use tokio::runtime::Handle;
use toolbox_cli::Exit;
use toolbox_cli::args::{Confirm, Radio, RadioArgs};
use toolbox_cli::confirm::Prompt;
use toolbox_cli::output::Glyphs;
use toolbox_plan::Area;
use toolbox_state::network::{RadioAccess, RadioSwitch, RadioTarget, rfkill_arguments};
use toolbox_system::NetworkActions;

use crate::apply::Branch;
use crate::interrupt::Ask;
use crate::out::{Out, failure, say_error, unavailable};

/// Whether this session may switch radios, and what switches them.
pub(super) struct Rfkill {
    pub(super) access: RadioAccess,
    pub(super) actions: Arc<dyn NetworkActions>,
}

/// The switch runs at once, as on the page. It is shown and asked first
/// like every change.
pub(super) fn radio(
    args: &RadioArgs,
    rfkill: &Rfkill,
    prompt: &mut dyn Prompt,
    runtime: &Handle,
    out: &mut Out<'_>,
) -> Exit {
    match rfkill.access {
        RadioAccess::Allowed => {}
        RadioAccess::Denied => {
            say_error(
                out,
                "this session may not switch radios\nlog in at the computer itself, or ask an administrator",
            );

            return Exit::PageRule;
        }
        RadioAccess::Missing => {
            return unavailable("the radio switch device /dev/rfkill is missing", out);
        }
    }

    let on = args.state.on();
    let (target, blocks) = match args.radio {
        Radio::Wifi => (RadioTarget::Wifi, !on),
        Radio::Bluetooth => (RadioTarget::Bluetooth, !on),
        Radio::Flight => (RadioTarget::All, on),
    };

    let switch = if blocks {
        RadioSwitch::Block
    } else {
        RadioSwitch::Unblock
    };

    let confirm = args.confirm;
    let command = format!("rfkill {}", rfkill_arguments(target, switch).join(" "));
    let glyphs = crate::apply::glyphs(out.settings().glyphs, !confirm.json);
    planned(label(target, switch), command, glyphs, confirm, out);
    let question = crate::apply::question(glyphs, 1);
    if let Some(ended) =
        crate::apply::confirmed(prompt, confirm, Ask::Question(&question), runtime, out)
    {
        return ended;
    }

    let switched = rfkill.actions.set_radio(target, switch);
    if let Err(error) = &switched {
        failure(out, "the radio was not switched", Some(&error.to_string()));
    }

    if confirm.json {
        write!(out, "{}", crate::apply::done_line(switched.is_ok()));
    }

    if switched.is_ok() {
        Exit::Success
    } else {
        Exit::Failure
    }
}

/// The one step as a plan is shown, with the hint of a dry run.
fn planned(
    label: &'static str,
    command: String,
    glyphs: Glyphs,
    confirm: Confirm,
    out: &mut Out<'_>,
) {
    if confirm.json {
        write!(out, "{}", crate::apply::plan_line(&[vec![command]]));
        return;
    }

    let paint = out.paint().glyphs(glyphs);
    let step = Branch {
        label,
        area: Area::Network,
        lines: vec![command],
    };

    write!(out, "{}", crate::apply::tree_of(paint, &[step]));
    if confirm.dry_run {
        writeln!(out, "\n{}", paint.hint(crate::apply::DRY_RUN_HINT));
    }
}

/// What the switch turns on or off. Blocking every radio turns airplane
/// mode on.
pub(super) const fn label(target: RadioTarget, switch: RadioSwitch) -> &'static str {
    match (target, switch) {
        (RadioTarget::Wifi, RadioSwitch::Unblock) => "Turn on Wi-Fi",
        (RadioTarget::Wifi, RadioSwitch::Block) => "Turn off Wi-Fi",
        (RadioTarget::Bluetooth, RadioSwitch::Unblock) => "Turn on Bluetooth",
        (RadioTarget::Bluetooth, RadioSwitch::Block) => "Turn off Bluetooth",
        (RadioTarget::All, RadioSwitch::Block) => "Turn on airplane mode",
        (RadioTarget::All, RadioSwitch::Unblock) => "Turn off airplane mode",
    }
}
