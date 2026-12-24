//! What a stopped or failed run leaves half done. The same command plans
//! from the edited file, so it never comes back to the step that puts the
//! edit into effect, nor to a package pacman lists already.

#[cfg(test)]
mod tests;

use toolbox_core::StepEnd;
use toolbox_plan::{Plan, PlannedAction, RootAction};
use toolbox_text::joined;

use super::Ended;

/// The words for the packages of `plan` whose install was stopped, `None`
/// when none was. Pacman may have listed them before their install scripts
/// ran.
pub(super) fn cut_off(plan: &Plan, ended: &Ended) -> Option<String> {
    let step = plan
        .steps()
        .iter()
        .find(|step| ended.cancelled == Some(step.id) && ended.started.contains(&step.id))?;

    let packages = step.action.installs()?;
    let names = joined(packages.iter());
    let again = step.action.reinstall_command()?;

    Some(format!(
        "the install was stopped, so the setup of {names} may be incomplete\n\
         install again to repair that: {again}"
    ))
}

/// The words for the step of `plan` that still has to run after its edit
/// was made, `None` when none is left.
pub(super) fn unfinished(plan: &Plan, ended: &Ended) -> Option<String> {
    let edited = plan
        .steps()
        .iter()
        .any(|step| ended.end_of(step.id) == StepEnd::Well);

    let left = plan
        .steps()
        .iter()
        .find(|step| follows_edits(&step.action) && ended.end_of(step.id) != StepEnd::Well)?;

    edited.then(|| {
        format!(
            "the change is written, but \"{}\" did not finish\n\
             the same command does not run it again, so run it as root: {}",
            left.action.label(),
            left.action.command_lines().join(", then ")
        )
    })
}

const fn follows_edits(action: &PlannedAction) -> bool {
    matches!(
        action,
        PlannedAction::Root(
            RootAction::GenerateGrubConfig
                | RootAction::GenerateLocales
                | RootAction::RebuildUkis { initramfs: _ }
        )
    )
}
