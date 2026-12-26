//! A queued change of the kernel command line, by its words: parameters
//! that someone else sets before the change is applied stay.

#[cfg(test)]
mod tests;

use std::fmt;

use serde::{Deserialize, Serialize};

use super::parameters::{InvalidKernelParametersError, KernelParameters};

/// `remove` goes before `add` is put at the end of the line.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParametersChange {
    pub add: KernelParameters,
    pub remove: KernelParameters,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ParametersChangeError {
    #[error(
        "the kernel command line holds quotes, other characters or a second line with += \
         that are only changed by hand"
    )]
    Custom,
    #[error(transparent)]
    Invalid(#[from] InvalidKernelParametersError),
}

impl ParametersChange {
    /// What turns the line `now` into `wanted`.
    pub fn between(now: &KernelParameters, wanted: &KernelParameters) -> Self {
        let (remove, add) = now.steps_to(wanted);

        Self { add, remove }
    }

    /// The line after the change. `now` is `None` for a line whose words
    /// cannot be told apart.
    ///
    /// # Errors
    ///
    /// [`ParametersChangeError`] for such a line, and for one that would get
    /// too long.
    pub fn on(
        &self,
        now: Option<&KernelParameters>,
    ) -> Result<KernelParameters, ParametersChangeError> {
        let kept = self.remove.iter().fold(
            now.ok_or(ParametersChangeError::Custom)?.clone(),
            |line, word| line.without(word.as_str()),
        );

        self.add
            .iter()
            .try_fold(kept, |line, word| line.with(word.clone()))
            .map_err(Into::into)
    }

    pub fn is_met_by(&self, now: Option<&KernelParameters>) -> bool {
        now.is_some() && self.on(now).ok().as_ref() == now
    }
}

/// The words of the change, as `with gt=1 and without quiet`.
impl fmt::Display for ParametersChange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { add, remove } = self;

        if !add.is_empty() {
            write!(f, "with {add}")?;
        }

        if !add.is_empty() && !remove.is_empty() {
            f.write_str(" and ")?;
        }

        if !remove.is_empty() {
            write!(f, "without {remove}")?;
        }

        Ok(())
    }
}
