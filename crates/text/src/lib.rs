//! Text from outside (a server's answer, a package description, a file a
//! user wrote). [`OutsideText`] is the only type that marks it, and only
//! [`plain`], [`plain_up_to`], [`OutsideText::keep_lines`] and its
//! `Deserialize` make one, so a field typed `OutsideText` cannot hold a raw
//! string by accident.

#[cfg(test)]
mod tests;

mod outside;
mod phrase;
mod size;

pub use self::outside::OutsideText;
pub use self::phrase::{counted, joined};
pub use self::size::{Unit, size, size_parts};

/// Whether `character` must not reach the display, as it would change how
/// the text around it reads.
pub fn is_hidden(character: char) -> bool {
    character.is_control()
        || matches!(
            character,
            '\u{202a}'..='\u{202e}'
                | '\u{2060}'..='\u{206f}'
                | '\u{200b}'..='\u{200f}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{061c}'
                | '\u{feff}'
                | '\u{00ad}'
                | '\u{180e}'
                | '\u{115f}'
                | '\u{1160}'
                | '\u{3164}'
                | '\u{ffa0}'
                | '\u{fff9}'..='\u{fffb}'
                | '\u{e0000}'..='\u{e007f}'
        )
}

/// The characters of `text` that [`is_hidden`] does not name.
fn visible(text: &str) -> impl Iterator<Item = char> + '_ {
    text.chars().filter(|character| !is_hidden(*character))
}

/// `text` without its hidden characters, on one line.
pub fn plain(text: &str) -> OutsideText {
    OutsideText::from_visible(visible(text).collect())
}

/// [`plain`], cut to its first `max` characters.
pub fn plain_up_to(text: &str, max: usize) -> OutsideText {
    OutsideText::from_visible(visible(text).take(max).collect())
}

/// The text of a checked value or of the outside text that failed the
/// check, as the file or the system has it.
pub fn checked_text<T>(value: &Result<T, OutsideText>) -> &str
where
    T: AsRef<str>,
{
    match value {
        Ok(value) => value.as_ref(),
        Err(text) => text.as_str(),
    }
}

/// A checked value or the outside text that failed the check, as the one
/// string both were before the check, so a JSON field keeps its form.
///
/// # Errors
///
/// Whatever the serializer fails with.
pub fn serialize_text<T, S>(
    value: &Result<T, OutsideText>,
    serializer: S,
) -> Result<S::Ok, S::Error>
where
    T: AsRef<str>,
    S: serde::Serializer,
{
    serializer.serialize_str(checked_text(value))
}

/// [`serialize_text`] of a value that may be unset, which is written as `null`.
///
/// # Errors
///
/// Whatever the serializer fails with.
pub fn serialize_optional_text<T, S>(
    value: &Option<Result<T, OutsideText>>,
    serializer: S,
) -> Result<S::Ok, S::Error>
where
    T: AsRef<str>,
    S: serde::Serializer,
{
    match value {
        Some(value) => serializer.serialize_some(checked_text(value)),
        None => serializer.serialize_none(),
    }
}
