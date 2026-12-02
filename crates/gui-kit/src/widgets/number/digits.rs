//! The text of a number field while it is typed. Only digits go in, so a
//! refused letter never moves the caret.

use core::any::TypeId;
use core::ops::Range;

use egui::TextBuffer;
use egui::epaint::text::CharIndex;

use super::super::text::byte_range;

#[derive(Clone, Debug, Default)]
pub struct Digits(String);

impl Digits {
    pub fn of(number: u32) -> Self {
        Self(number.to_string())
    }

    pub fn set(&mut self, number: u32) {
        self.0 = number.to_string();
    }
}

impl TextBuffer for Digits {
    fn is_mutable(&self) -> bool {
        true
    }

    fn as_str(&self) -> &str {
        &self.0
    }

    /// Inserts the digits of `text` and drops the rest.
    fn insert_text(&mut self, text: &str, char_index: CharIndex) -> usize {
        let digits: String = text.chars().filter(char::is_ascii_digit).collect();
        let byte = self.byte_index_from_char_index(char_index);
        self.0.insert_str(byte.0, &digits);
        digits.chars().count()
    }

    fn delete_char_range(&mut self, char_range: Range<CharIndex>) {
        self.0.drain(byte_range(self, char_range));
    }

    fn type_id(&self) -> TypeId {
        TypeId::of::<Self>()
    }
}
