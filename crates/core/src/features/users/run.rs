//! A new password and a new account run at once.
//!
//! The page stays open while they do. The outcome shows on the page, with the
//! Console one click away, because switching the whole window for a few lines
//! of output loses the user.

#[cfg(test)]
mod tests;

use toolbox_plan::UserName;

use crate::features::PlanEnd;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunKind {
    Password,
    NewAccount,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunPhase {
    /// Sent to the apply service, which has not answered yet. The end of
    /// another plan may come first.
    Sent,
    Running,
    Done,
    Failed,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum PageRun {
    #[default]
    None,
    Run {
        kind: RunKind,
        user: UserName,
        phase: RunPhase,
    },
}

/// A form kept while the run it sent goes, so a failed run can give it
/// back. The form holds no password: the run took the only copy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Retry<F> {
    form: F,
    kind: RunKind,
    user: UserName,
    /// The run of this form was seen sent or running. An outcome before
    /// that belongs to an earlier try.
    started: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RetryStep<F> {
    Wait(Retry<F>),
    Reopen(F),
    Forget,
}

impl PageRun {
    pub const fn sent(kind: RunKind, user: UserName) -> Self {
        Self::Run {
            kind,
            user,
            phase: RunPhase::Sent,
        }
    }

    /// The state once a plan ended. The window hands on only the start
    /// reported under this run's plan id, and plans run one after the
    /// other, so the first end after that start is the end of this run.
    #[must_use = "returns the new value, the old one stays as it was"]
    pub fn finished(self, end: PlanEnd) -> Self {
        self.moved(
            RunPhase::Running,
            match end {
                PlanEnd::Succeeded => RunPhase::Done,
                PlanEnd::Failed | PlanEnd::Stopped => RunPhase::Failed,
            },
        )
    }

    /// The state once a plan started: this run, or a later one, whose end is
    /// not told as this one's.
    #[must_use = "returns the new value, the old one stays as it was"]
    pub fn started(self) -> Self {
        match self {
            Self::Run {
                phase: RunPhase::Done | RunPhase::Failed,
                kind: _,
                user: _,
            } => Self::None,
            other @ (Self::None
            | Self::Run {
                kind: _,
                user: _,
                phase: _,
            }) => other.moved(RunPhase::Sent, RunPhase::Running),
        }
    }

    /// The kind and user of a run that went well.
    pub const fn done(&self) -> Option<(RunKind, &UserName)> {
        match self {
            Self::Run {
                kind,
                user,
                phase: RunPhase::Done,
            } => Some((*kind, user)),
            Self::None
            | Self::Run {
                kind: _,
                user: _,
                phase: _,
            } => None,
        }
    }

    /// The apply service refused the sent run, because another plan runs.
    #[must_use = "returns the new value, the old one stays as it was"]
    pub fn refused(self) -> Self {
        match self {
            Self::Run {
                phase: RunPhase::Sent,
                kind: _,
                user: _,
            } => Self::None,
            other @ (Self::None
            | Self::Run {
                kind: _,
                user: _,
                phase: _,
            }) => other,
        }
    }

    fn moved(self, from: RunPhase, to: RunPhase) -> Self {
        match self {
            Self::Run { kind, user, phase } if phase == from => Self::Run {
                kind,
                user,
                phase: to,
            },
            other @ (Self::None
            | Self::Run {
                kind: _,
                user: _,
                phase: _,
            }) => other,
        }
    }
}

impl<F> Retry<F> {
    pub const fn new(form: F, kind: RunKind, user: UserName) -> Self {
        Self {
            form,
            kind,
            user,
            started: false,
        }
    }

    /// What becomes of the form once the page's run is `run`: back after a
    /// failure or a refusal, gone after success.
    #[must_use = "the form is inside the step"]
    pub fn step(self, run: &PageRun) -> RetryStep<F> {
        let PageRun::Run { kind, user, phase } = run else {
            return if self.started {
                RetryStep::Reopen(self.form)
            } else {
                RetryStep::Wait(self)
            };
        };

        if !self.is(*kind, user) {
            return RetryStep::Wait(self);
        }

        match phase {
            RunPhase::Sent | RunPhase::Running => RetryStep::Wait(Self {
                started: true,
                ..self
            }),
            RunPhase::Failed if self.started => RetryStep::Reopen(self.form),
            RunPhase::Done if self.started => RetryStep::Forget,
            RunPhase::Done | RunPhase::Failed => RetryStep::Wait(self),
        }
    }

    fn is(&self, kind: RunKind, user: &UserName) -> bool {
        self.kind == kind && self.user == *user
    }
}
