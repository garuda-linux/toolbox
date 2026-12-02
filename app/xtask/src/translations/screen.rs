//! Transifex text is outside text. Before a translation reaches a Fluent
//! file it is screened for characters a reviewer cannot see, and the file
//! that results is parsed again and held against English.

#[cfg(test)]
mod tests;

use std::collections::HashSet;

use super::model::Message;
use super::parsed;

/// A character in a translation that its reviewer cannot see.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[error("holds the hidden character U+{:04X}", u32::from(*.0))]
pub struct HiddenCharError(pub char);

/// The first character of `text` that hides itself or reorders what is
/// shown: controls but line breaks and tabs, bidi controls and
/// zero-width characters.
pub(super) fn hidden(text: &str) -> Option<char> {
    text.chars()
        .find(|letter| toolbox_text::is_hidden(*letter) && !matches!(letter, '\n' | '\t'))
}

/// `written` holds only English's ids.
///
/// # Errors
///
/// The first message that is not, or a file that no longer parses.
pub(super) fn matches_english(
    stem: &str,
    english: &[Message],
    written: &str,
) -> anyhow::Result<()> {
    let ids: HashSet<&str> = english.iter().map(|source| source.id.as_str()).collect();

    for message in parsed(stem, written).map_err(anyhow::Error::msg)? {
        if !ids.contains(message.id.as_str()) {
            anyhow::bail!("{stem}.ftl: {} is no English message", message.id);
        }
    }

    Ok(())
}

/// `text`, unless it hides a character from its reviewer.
pub(super) fn screened(text: &str) -> Result<&str, HiddenCharError> {
    hidden(text).map_or(Ok(text), |letter| Err(HiddenCharError(letter)))
}
