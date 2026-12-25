//! The name rules of systemd-boot. `loader.conf` takes one word after a
//! setting's name, so none of these holds a blank or a line break.

#[cfg(test)]
mod tests;

use super::rules::{check_characters, check_shape};
use super::{KernelRelease, Name, NameKind, Reason, Rule};

const ENTRY_MARKS: &str = "._+-@~";

const GLOB_MARKS: &str = "*?[]";

const MAX_ENTRY_CHARS: usize = 255;

pub type LoaderEntryId = Name<LoaderEntryRule>;
pub type LoaderDefault = Name<LoaderDefaultRule>;

#[derive(Debug)]
pub struct LoaderEntryRule;
#[derive(Debug)]
pub struct LoaderDefaultRule;

impl Rule for LoaderEntryRule {
    const KIND: NameKind = NameKind::LoaderEntry;

    fn check(value: &str) -> Result<(), Reason> {
        check_shape(value, MAX_ENTRY_CHARS, |first| {
            first.is_ascii_alphanumeric()
        })?;
        check_characters(value, |character| {
            character.is_ascii_alphanumeric() || ENTRY_MARKS.contains(character)
        })
    }
}

impl Rule for LoaderDefaultRule {
    const KIND: NameKind = NameKind::LoaderDefault;

    fn check(value: &str) -> Result<(), Reason> {
        check_shape(value, MAX_ENTRY_CHARS, |first| {
            first.is_ascii_alphanumeric() || "@*?[".contains(first)
        })?;
        check_characters(value, |character| {
            character.is_ascii_alphanumeric()
                || ENTRY_MARKS.contains(character)
                || GLOB_MARKS.contains(character)
        })
    }
}

/// Every character an entry id may hold is one a default may hold too.
impl From<&LoaderEntryId> for LoaderDefault {
    fn from(id: &LoaderEntryId) -> Self {
        Self {
            value: id.as_str().to_owned(),
            rule: core::marker::PhantomData,
        }
    }
}

impl Name<LoaderDefaultRule> {
    pub fn saved() -> Self {
        Self {
            value: "@saved".to_owned(),
            rule: core::marker::PhantomData,
        }
    }

    pub fn is_saved(&self) -> bool {
        self.value == "@saved"
    }

    /// Whether the entry it names belongs to the kernel of `release`, which
    /// its id holds. A pattern of [`crate::sdboot::LoaderEntry::default_pattern`]
    /// holds the flavour alone.
    pub fn goes_with(&self, release: &KernelRelease) -> bool {
        let file = self.as_str();
        let Some(stem) = file
            .strip_suffix(".efi")
            .or_else(|| file.strip_suffix(".conf"))
        else {
            return false;
        };

        let stem = stem.strip_suffix("-fallback").unwrap_or(stem);
        let ends = |ending: &str, before: &str| {
            stem.strip_suffix(ending)
                .is_some_and(|start| start.ends_with(before))
        };

        ends(release.as_str(), "-") || release.flavour().is_some_and(|flavour| ends(flavour, "*-"))
    }
}

impl KernelRelease {
    /// `garuda` of `7.3.1-1-garuda`, which an update keeps.
    pub(crate) fn flavour(&self) -> Option<&str> {
        self.as_str()
            .rsplit_once('-')
            .map(|(_, last)| last)
            .filter(|last| last.starts_with(|first: char| first.is_ascii_alphabetic()))
    }
}
