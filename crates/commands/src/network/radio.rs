//! The radio switches, as the user through rfkill.

use std::sync::Arc;

use tokio::runtime::Handle;
use toolbox_cli::Exit;
use toolbox_cli::args::{Confirm, Radio, RadioArgs};
use toolbox_cli::confirm::Prompt;
use toolbox_cli::output::Row;
use toolbox_state::network::{RadioAccess, RadioSwitch, RadioTarget, rfkill_arguments};
use toolbox_system::{NetworkActions as _, NetworkSource, SystemActions};

use crate::out::{Out, failure, say_error, unavailable};

/// The switch runs at once through rfkill or NetworkManager, as the page
/// does. It is shown and asked first like every change.
pub(super) fn radio(
    args: &RadioArgs,
    source: Arc<dyn NetworkSource>,
    prompt: &mut dyn Prompt,
    runtime: &Handle,
    out: &mut Out<'_>,
) -> Exit {
    match source.radio_access() {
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
    planned(command, confirm, out);
    if confirm.dry_run {
        return Exit::Success;
    }

    if !confirm.json {
        crate::apply::set_apart(prompt, confirm.asking(), out);
    }

    if let Some(refused) = crate::interrupt::asked(prompt, confirm.asking(), None, runtime, out) {
        return refused;
    }

    let switched = SystemActions::new(source).set_radio(target, switch);
    if let Err(error) = &switched {
        failure(out, "the radio was not switched", &error.to_string());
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
fn planned(command: String, confirm: Confirm, out: &mut Out<'_>) {
    if confirm.json {
        write!(out, "{}", crate::apply::plan_line(&[vec![command]]));
        return;
    }

    let paint = out.paint();
    let rows = [Row::plain([command])];
    write!(out, "{}", paint.list("Planned", Some("1 step"), &[], &rows));
    if confirm.dry_run {
        let hint = paint.hint("run it without --dry-run to carry it out");
        writeln!(out, "\n{hint}");
    }
}
