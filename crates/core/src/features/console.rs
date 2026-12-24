//! The apply Console: why a plan stopped outside any step, and how one
//! that ended well reads. The UI maps the codes to translated text.

pub mod ending;
pub mod run;

#[cfg(test)]
mod tests;

use toolbox_plan::{PlannedAction, UserAction};

/// Lines the Console keeps above its screen while a review shows. A review
/// that fills them is stopped, as its start may be gone unread.
pub const REVIEW_HISTORY_LINES: usize = 100_000;

/// The helper or the steps that run as the user failed outside a step.
#[derive(Clone, Copy, Debug, PartialEq, Eq, strum::IntoStaticStr, strum::EnumIter)]
#[strum(serialize_all = "kebab-case")]
pub enum HelperFailure {
    /// A step that needs a password came without one. Checked before the
    /// helper starts, which would wait for it forever.
    MissingSecret,
    Start,
    /// pkexec itself cannot run here, for example a copy that is not
    /// setuid root. The detail is its own words.
    Pkexec,
    /// The helper started without the pipes it is talked to through.
    NoPipes,
    Lost,
    /// The helper ended before it reported the plan done: killed or
    /// crashed.
    Ended,
    UserSteps,
}

/// What a step is to the one who watches it run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepKind {
    Plain,
    /// Shows the build files and waits for `y` and Enter before any build.
    /// The Console shows Continue for it only.
    Review,
}

impl HelperFailure {
    pub fn as_str(self) -> &'static str {
        self.into()
    }
}

impl StepKind {
    pub const fn of(action: &PlannedAction) -> Self {
        match action {
            PlannedAction::User(UserAction::ReviewAur { bases: _ }) => Self::Review,
            PlannedAction::Root(_) | PlannedAction::User(_) => Self::Plain,
        }
    }
}
