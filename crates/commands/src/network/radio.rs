//! The radio switches, as the user through rfkill.

use std::sync::Arc;

use toolbox_cli::Exit;
use toolbox_cli::args::{OnOff, Radio};
use toolbox_state::network::{RadioAccess, RadioSwitch, RadioTarget};
use toolbox_system::{NetworkActions as _, NetworkSource, SystemActions};

use crate::out::{Out, failure, say_error, unavailable};

/// The switch runs at once through rfkill or NetworkManager, as the page
/// does, so it asks nothing.
pub(super) fn radio(
    radio: Radio,
    state: OnOff,
    source: Arc<dyn NetworkSource>,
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

    let on = state.on();
    let (target, blocks) = match radio {
        Radio::Wifi => (RadioTarget::Wifi, !on),
        Radio::Bluetooth => (RadioTarget::Bluetooth, !on),
        Radio::Flight => (RadioTarget::All, on),
    };

    let switch = if blocks {
        RadioSwitch::Block
    } else {
        RadioSwitch::Unblock
    };

    match SystemActions::new(source).set_radio(target, switch) {
        Ok(()) => Exit::Success,
        Err(error) => {
            failure(out, "the radio was not switched", &error.to_string());
            Exit::Failure
        }
    }
}
