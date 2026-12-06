//! Whether a Nerd Font is installed, as fontconfig names the families. The
//! command line draws its glyphs only then.

#[cfg(test)]
mod tests;

use toolbox_exec::{Environment, locate_program};
use toolbox_plan::procedure::Program;

use crate::command;

/// Blocks on `fc-list`. Without fontconfig the answer is no.
pub fn nerd_font_installed() -> bool {
    let program = locate_program(Program::FcList, Environment::Inherited);

    command::output(program.as_os_str(), &[":", "family"])
        .is_ok_and(|listed| names_nerd_font(&listed))
}

fn names_nerd_font(listed: &str) -> bool {
    listed.lines().any(|line| line.contains("Nerd Font"))
}
