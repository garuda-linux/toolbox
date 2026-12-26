use core::ops::Deref;
use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Stands where [`with_seams`] dropped a character.
pub const SEAM: char = '\u{200b}';

/// Builds one emoji out of several.
const JOINER: char = '\u{200d}';

/// Boxes the digit or sign before it.
const KEYCAP: char = '\u{20e3}';

/// Text from outside without hidden characters, except those
/// [`Self::keep_lines`] and [`Self::of_output`] keep. Its own type, so text
/// that was never cleaned cannot be shown.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct OutsideText(String);

impl OutsideText {
    /// `text` with its hidden characters dropped, but its line breaks and
    /// tabs kept. For file text, diffs and multi-line details.
    pub fn keep_lines(text: &str) -> Self {
        Self(text.chars().filter(|letter| stays(*letter)).collect())
    }

    /// What programs printed, to copy or share.
    ///
    /// [`Self::keep_lines`] with the joiners inside emoji, without the
    /// variation selectors elsewhere, and with a line break for each
    /// character that starts a line on a terminal or in a viewer.
    pub fn of_output(text: &str) -> Self {
        Self(without_seams(&with_seams(text)))
    }

    pub(crate) const fn from_visible(text: String) -> Self {
        Self(text)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn into_string(self) -> String {
        self.0
    }
}

// toolbox-lint: allow(deref-inheritance) It is text, and `str` has no method that adds a hidden character.
impl Deref for OutsideText {
    type Target = str;

    fn deref(&self) -> &str {
        &self.0
    }
}

impl AsRef<str> for OutsideText {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for OutsideText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl PartialEq<str> for OutsideText {
    fn eq(&self, other: &str) -> bool {
        self.0 == other
    }
}

impl PartialEq<&str> for OutsideText {
    fn eq(&self, other: &&str) -> bool {
        self.0 == *other
    }
}

impl Serialize for OutsideText {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&self.0)
    }
}

/// Read text goes through [`crate::plain`] too, so a stored or sent text
/// cannot bring hidden characters back past the type. It comes back as one
/// line, so a text of [`OutsideText::keep_lines`] keeps no line break.
impl<'de> Deserialize<'de> for OutsideText {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let text = String::deserialize(deserializer)?;

        Ok(crate::plain(&text))
    }
}

/// [`OutsideText::of_output`] with a [`SEAM`] in place of each dropped
/// character. The text around it reads as one word once it is gone, which
/// hides a name from whoever looks for whole words.
pub fn with_seams(text: &str) -> String {
    let mut marked = String::with_capacity(text.len());
    let mut kept = None;
    let mut characters = text.chars().peekable();

    while let Some(character) = characters.next() {
        let next = characters.peek().copied();
        let stands = match character {
            // Several can stand before the line break of a terminal.
            '\r' if matches!(next, Some('\r' | '\n')) => continue,
            '\r' | '\u{2028}' | '\u{2029}' => '\n',
            // Any other joiner would split a name.
            JOINER if kept.is_some_and(in_emoji) && next.is_some_and(in_emoji) => JOINER,
            _ if stays(character)
                && (!is_selector(character)
                    || kept.is_some_and(|before| takes_selector(before, next))) =>
            {
                character
            }
            _ => {
                marked.push(SEAM);
                continue;
            }
        };

        marked.push(stands);
        kept = Some(stands);
    }

    marked
}

pub fn without_seams(marked: &str) -> String {
    marked.replace(SEAM, "")
}

fn stays(character: char) -> bool {
    matches!(character, '\n' | '\t') || !crate::is_hidden(character)
}

/// Picks the text or the emoji form of the character before it, which shows
/// nowhere else.
const fn is_selector(character: char) -> bool {
    matches!(character, '\u{fe00}'..='\u{fe0f}')
}

/// Whether a selector between the two belongs to an emoji and not to a
/// name: `next` tells the keycap of a digit from the digit of a name.
fn takes_selector(before: char, next: Option<char>) -> bool {
    in_emoji(before) || next == Some(KEYCAP) && matches!(before, '0'..='9' | '#' | '*')
}

/// No letter or digit, and no ASCII sign, as names and addresses hold
/// those too.
fn in_emoji(character: char) -> bool {
    !character.is_ascii() && !character.is_alphanumeric() && !crate::is_hidden(character)
}
