//! What the log cannot do, said in the form of the command's output.

#[cfg(test)]
mod tests;

use parking_lot::Mutex;

use crate::out::{Json, Out, OutputSettings, warn};

/// The problems of a change under `--json`. Any thread may log, and the
/// command holds standard output, so a line written there at once could
/// wait for the command while the command waits for the log.
static KEPT: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Tells `problem` at once on standard error, or keeps it for [`say`].
pub fn tell(settings: OutputSettings, problem: &str) {
    match settings.json {
        Json::Lines => KEPT.lock().push(problem.to_owned()),
        Json::Read | Json::Off => warn(settings, problem),
    }
}

/// Writes the kept problems as `warning` lines.
pub fn say(out: &mut Out<'_>) {
    let kept = core::mem::take(&mut *KEPT.lock());

    for problem in kept {
        write!(out, "{}", crate::apply::warning_line(&problem));
    }
}
