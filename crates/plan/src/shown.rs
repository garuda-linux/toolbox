#[cfg(test)]
mod tests;

use std::fmt;

const SHOWN_CHARACTERS: usize = 64;

/// A character of a refused value as a message shows it: spelled out
/// where it does not show or steers the terminal, a quote as it was typed.
#[derive(Debug)]
pub struct ShownChar(pub char);

/// The start of a refused value with its control characters spelled out.
/// The value is the caller's: megabytes long, or escape sequences for the
/// terminal and the log that show the message.
#[derive(Debug)]
pub struct Shown<'value> {
    value: &'value str,
    limit: usize,
}

impl<'value> Shown<'value> {
    pub const fn new(value: &'value str) -> Self {
        Self::up_to(value, SHOWN_CHARACTERS)
    }

    /// For a text that is a message of its own, such as a decoder's error,
    /// which needs more room than a value.
    pub const fn up_to(value: &'value str, limit: usize) -> Self {
        Self { value, limit }
    }

    /// Whether the value is longer than what shows of it.
    pub fn is_cut(&self) -> bool {
        self.value.chars().nth(self.limit).is_some()
    }
}

impl fmt::Display for Shown<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut characters = self.value.chars();

        for character in characters.by_ref().take(self.limit) {
            write!(f, "{}", ShownChar(character))?;
        }

        if characters.next().is_some() {
            f.write_str("…")?;
        }

        Ok(())
    }
}

impl fmt::Display for ShownChar {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            quote @ ('"' | '\'') => write!(f, "{quote}"),
            other => write!(f, "{}", other.escape_debug()),
        }
    }
}
