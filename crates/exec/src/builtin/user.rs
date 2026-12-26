//! The writes to files in the user's home. They need one, which a runner
//! may lack.

use std::path::Path;

use toolbox_plan::protocol::Outcome;
use toolbox_plan::{HomeWrite, StepId, Toggle, UserConfigEdit};

use super::change::changed;
use super::{edit_user_config, write_home_file};
use crate::apply::EventSink;
use crate::report::failure;

pub fn user_config(
    home: Option<&Path>,
    step: StepId,
    edit: &UserConfigEdit,
    on: Toggle,
    sink: &mut dyn EventSink,
) -> Outcome {
    match home {
        Some(home) => {
            // The display form, with the leading `~/` the user knows.
            let file = edit.path().to_string();

            changed(step, sink, &file, edit_user_config(home, edit, on))
        }
        None => failure(
            step,
            sink,
            format!("{edit} is a file of the user, so only the app may change it"),
        ),
    }
}

pub fn home_write(
    home: Option<&Path>,
    step: StepId,
    write: &HomeWrite,
    sink: &mut dyn EventSink,
) -> Outcome {
    let file = format!("~/{}", write.path.as_str());
    match home {
        Some(home) => changed(step, sink, &file, write_home_file(home, write)),
        None => failure(
            step,
            sink,
            format!("{file} is a file of the user, so only the app may write it"),
        ),
    }
}
