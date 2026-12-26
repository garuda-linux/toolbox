//! What an edit of `/etc/default/grub` replaces, for the Console: a value
//! someone set since the change was queued is named there, not lost
//! without a word.

#[cfg(test)]
mod tests;

use std::fmt;

use toolbox_text::OutsideText;

use super::defaults::{grub_text, grub_value, written};
use super::setting::{GrubSetting, GrubSettings};

/// `GRUB_TIMEOUT=7 replaces 9`, or `GRUB_THEME is commented out, it was
/// "/a/theme.txt"`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReplacedValue {
    variable: &'static str,
    old: OutsideText,
    /// `None` when the variable is commented out instead.
    new: Option<String>,
}

impl GrubSettings {
    /// The values in `config` that [`Self::apply`] would replace, each as
    /// the file has it. A variable the file does not set is left out.
    pub fn replaced(&self, config: &str) -> Vec<ReplacedValue> {
        self.as_slice()
            .iter()
            .filter_map(|setting| replaced(setting, config))
            .collect()
    }
}

impl fmt::Display for ReplacedValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (variable, old) = (self.variable, self.old.as_str());

        match &self.new {
            Some(new) => write!(f, "{variable}={new} replaces {old}"),
            None => write!(f, "{variable} is commented out, it was {old}"),
        }
    }
}

fn replaced(setting: &GrubSetting, config: &str) -> Option<ReplacedValue> {
    let variable = setting.key().variable();
    let old = grub_text(config, variable)?;
    let new = setting.value(config).ok()?;

    if new.is_some() && grub_value(config, variable) == new {
        return None;
    }

    Some(ReplacedValue {
        variable,
        old: toolbox_text::plain(if old.is_empty() { "\"\"" } else { &old }),
        new: new.map(|value| written(&value, false)),
    })
}
