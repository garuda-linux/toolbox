//! A kernel command line only a shell can work out, such as one with a
//! variable in it or one more line that extends it.

use super::super::{GrubSetting, GrubState};
use super::parameters;
use crate::ParametersChange;

const WITH_VARIABLE: &str = "GRUB_CMDLINE_LINUX_DEFAULT=\"quiet $EXTRA\"\n";

const EXTENDED: &str = "GRUB_CMDLINE_LINUX_DEFAULT=\"quiet\" # mine\n\
     GRUB_CMDLINE_LINUX_DEFAULT+=\" splash\"\n";

fn change(before: &str, after: &str) -> GrubSetting {
    GrubSetting::KernelParameters(ParametersChange::between(
        &parameters(before),
        &parameters(after),
    ))
}

#[test]
fn it_reads_as_written() {
    assert_eq!(
        GrubState::read(WITH_VARIABLE).kernel_parameters,
        Err(toolbox_text::plain("\"quiet $EXTRA\""))
    );
}

/// `quiet` is still in the file.
#[test]
fn it_meets_no_change_and_takes_none() {
    let state = GrubState::read(WITH_VARIABLE);

    for change in [change("quiet", ""), change("", "splash")] {
        assert!(!change.is_met_by(&state), "{change:?}");
        change.apply(WITH_VARIABLE).unwrap_err();
    }
}

#[test]
fn an_extended_line_reads_whole_and_takes_no_change() {
    let state = GrubState::read(EXTENDED);

    assert_eq!(
        state.kernel_parameters,
        Err(toolbox_text::plain(
            "GRUB_CMDLINE_LINUX_DEFAULT=\"quiet\" GRUB_CMDLINE_LINUX_DEFAULT+=\" splash\""
        ))
    );

    for change in [change("quiet splash", "quiet"), change("", "splash")] {
        assert!(!change.is_met_by(&state), "{change:?}");
        change.apply(EXTENDED).unwrap_err();
    }
}
