/// What the Console says above the steps about a plan that is not the one
/// it shows. The run's own failures are a [`super::Problem`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConsoleRefusal {
    /// Another plan runs.
    Busy,
    /// The window before this one ended while it ran a plan.
    CutOff,
}
