//! The kernel command line as a list of words, so the page can add and
//! remove single parameters and no word can leave its quotes.

#[cfg(test)]
mod tests;

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::KernelParameter;

/// More than any real command line holds.
const MAX_PARAMETERS: usize = 128;

/// The words joined by blanks, as they land in the file.
const MAX_BYTES: usize = 1024;

/// A list longer than a command line holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum InvalidKernelParametersError {
    #[error("more than {max} kernel parameters")]
    TooMany { max: usize },
    #[error("a kernel command line longer than {max} bytes")]
    TooLong { max: usize },
}

/// A kernel command line as its words, in order.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Vec<KernelParameter>", into = "Vec<KernelParameter>")]
pub struct KernelParameters(Vec<KernelParameter>);

impl KernelParameters {
    /// # Errors
    ///
    /// [`InvalidKernelParametersError`] for more than `MAX_PARAMETERS` or
    /// `MAX_BYTES`.
    pub fn new(parameters: Vec<KernelParameter>) -> Result<Self, InvalidKernelParametersError> {
        if parameters.len() > MAX_PARAMETERS {
            return Err(InvalidKernelParametersError::TooMany {
                max: MAX_PARAMETERS,
            });
        }

        let blanks = parameters.len().saturating_sub(1);
        let bytes = parameters
            .iter()
            .map(|parameter| parameter.as_str().len())
            .sum::<usize>()
            + blanks;

        if bytes > MAX_BYTES {
            return Err(InvalidKernelParametersError::TooLong { max: MAX_BYTES });
        }

        Ok(Self(parameters))
    }

    /// The words of a command line. `None` when one of them is no
    /// [`KernelParameter`] or there are too many.
    pub fn parse(command_line: &str) -> Option<Self> {
        let words: Result<Vec<_>, _> = command_line
            .split_whitespace()
            .map(KernelParameter::new)
            .collect();

        Self::new(words.ok()?).ok()
    }

    pub fn iter(&self) -> impl Iterator<Item = &KernelParameter> {
        self.0.iter()
    }

    pub const fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The words to take from this line and the ones to put at its end, so
    /// that it becomes `wanted`. A word that moves is in both.
    pub(super) fn steps_to(&self, wanted: &Self) -> (Self, Self) {
        let mut own = self.0.iter();
        let stays = wanted
            .0
            .iter()
            .take_while(|word| own.any(|other| other == *word))
            .count();

        let (kept, add) = wanted.0.split_at(stays);
        let remove = self.0.iter().filter(|word| !kept.contains(word));

        (Self(remove.cloned().collect()), Self(add.to_vec()))
    }

    pub fn contains(&self, parameter: &str) -> bool {
        self.0.iter().any(|own| own.as_str() == parameter)
    }

    /// With `parameter` at the end, unless it is there already.
    ///
    /// # Errors
    ///
    /// [`InvalidKernelParametersError`] when the list is full.
    pub fn with(self, parameter: KernelParameter) -> Result<Self, InvalidKernelParametersError> {
        if self.contains(parameter.as_str()) {
            return Ok(self);
        }

        let mut parameters = self.0;

        parameters.push(parameter);
        Self::new(parameters)
    }

    /// With `parameter` where `line` has it, after the closest word before
    /// it that is still here. At the end when `line` has none.
    ///
    /// # Errors
    ///
    /// As [`Self::with`].
    pub fn with_as_in(
        self,
        parameter: KernelParameter,
        line: &Self,
    ) -> Result<Self, InvalidKernelParametersError> {
        if self.contains(parameter.as_str()) || !line.contains(parameter.as_str()) {
            return self.with(parameter);
        }

        let at = line
            .iter()
            .take_while(|word| **word != parameter)
            .filter_map(|word| self.0.iter().position(|own| own == word))
            .last()
            .map_or(0, |before| before + 1);

        let mut parameters = self.0;

        parameters.insert(at, parameter);
        Self::new(parameters)
    }

    /// Without every `parameter`.
    #[must_use = "returns the changed list"]
    pub fn without(mut self, parameter: &str) -> Self {
        self.0.retain(|own| own.as_str() != parameter);
        self
    }

    /// What `boot param remove` takes away: a name without `=` goes with
    /// every value it has, `loglevel` takes `loglevel=3`. A name with a
    /// value takes that one alone, so one of several `console=` can go.
    #[must_use = "returns the changed list"]
    pub fn removing(mut self, parameter: &str) -> Self {
        let by_name = !parameter.contains('=');

        self.0.retain(|own| {
            let name = own
                .as_str()
                .split_once('=')
                .map_or(own.as_str(), |(name, _)| name);

            own.as_str() != parameter && !(by_name && name == parameter)
        });

        self
    }
}

impl fmt::Display for KernelParameters {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, parameter) in self.0.iter().enumerate() {
            if index > 0 {
                f.write_str(" ")?;
            }

            f.write_str(parameter.as_str())?;
        }

        Ok(())
    }
}

impl TryFrom<Vec<KernelParameter>> for KernelParameters {
    type Error = InvalidKernelParametersError;

    fn try_from(parameters: Vec<KernelParameter>) -> Result<Self, Self::Error> {
        Self::new(parameters)
    }
}

impl From<KernelParameters> for Vec<KernelParameter> {
    fn from(parameters: KernelParameters) -> Self {
        parameters.0
    }
}
