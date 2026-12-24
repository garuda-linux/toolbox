//! The runner while a step runs that a cancel must not stop.

use core::ops::{Deref, DerefMut};

use super::{Guard, PtyRunner};

/// The runner, shielded from a cancel until this is dropped. A panic that
/// unwinds through the step drops it too, so the next program can be
/// cancelled again.
pub(super) struct Shielded<'runner>(&'runner mut PtyRunner);

impl<'runner> Shielded<'runner> {
    pub(super) const fn new(runner: &'runner mut PtyRunner) -> Self {
        runner.guard = Guard::Shielded;
        Self(runner)
    }
}

// toolbox-lint: allow(deref-inheritance) A guard is a pointer to the runner it shields.
impl Deref for Shielded<'_> {
    type Target = PtyRunner;

    fn deref(&self) -> &PtyRunner {
        self.0
    }
}

impl DerefMut for Shielded<'_> {
    fn deref_mut(&mut self) -> &mut PtyRunner {
        self.0
    }
}

impl Drop for Shielded<'_> {
    fn drop(&mut self) {
        self.0.guard = Guard::Cancellable;
    }
}
