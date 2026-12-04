//! A field for a whole number, its digits at the right as in a table. A
//! spin button to screen readers: Up and Down step the number.

mod digits;

use core::ops::RangeInclusive;
use std::fmt;

use egui::accesskit::Role;
use egui::{
    Align2, AsIdSalt, EventFilter, Id, IdSalt, Key, Modifiers, Response, TextBuffer as _, TextEdit,
    Ui,
};

pub use self::digits::Digits;
use super::field::{Parts, field, inset_field_with_unit, text_field_with_unit};
use super::spin::Step;

#[derive(Clone, Copy)]
enum Look<'a> {
    Plain,
    Unit(&'a str),
    Inset(&'a str),
}

/// A field for a `u32`, held to its range, as
/// `NumberField::new(name, value, range).width(..).unit(..).show(ui)`.
///
/// Only digits can be typed. The number counts once Enter or leaving the
/// field commits it, held to the range. Escape keeps the value it had. Up
/// and Down step it at once.
#[must_use = "a number field does nothing until it is shown"]
pub struct NumberField<'a> {
    value: &'a mut u32,
    range: RangeInclusive<u32>,
    width: Option<f32>,
    look: Look<'a>,
    name: &'a str,
    salt: Option<IdSalt>,
}

impl fmt::Debug for NumberField<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NumberField")
            .field("value", &self.value)
            .field("range", &self.range)
            .field("width", &self.width)
            .field("name", &self.name)
            .field("salt", &self.salt)
            .finish_non_exhaustive()
    }
}

/// What [`NumberField::show`] drew, and what the user set in it this frame.
#[derive(Debug)]
pub struct NumberResponse {
    pub response: Response,
    pub commit: Option<NumberCommit>,
}

/// A number the user set: typed and committed, or stepped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NumberCommit {
    /// The field was emptied and left, so the value stays.
    Cleared,
    /// `asked` was typed or stepped to, `kept` is it held to the range.
    Set { asked: u32, kept: u32 },
}

impl<'a> NumberField<'a> {
    /// `name` is what screen readers call the field. It also tells the field
    /// apart from the others of its ui unless [`Self::id_salt`] does.
    pub fn new(name: &'a str, value: &'a mut u32, range: RangeInclusive<u32>) -> Self {
        Self {
            value,
            range: ordered(range),
            width: None,
            look: Look::Plain,
            name,
            salt: None,
        }
    }

    pub const fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// `unit`, such as "s", after the number inside the field. The name
    /// should say it for screen readers, which do not hear the painted one.
    pub const fn unit(mut self, unit: &'a str) -> Self {
        self.look = Look::Unit(unit);
        self
    }

    /// The field with `unit` and without its own fill, for a control that
    /// paints the pill around it.
    pub(super) const fn inset_unit(mut self, unit: &'a str) -> Self {
        self.look = Look::Inset(unit);
        self
    }

    /// Tells the field apart from the other fields of its ui, which may
    /// share the name.
    pub fn id_salt(mut self, salt: impl AsIdSalt) -> Self {
        self.salt = Some(IdSalt::new(salt));
        self
    }

    pub fn show(self, ui: &mut Ui) -> NumberResponse {
        let Self {
            value,
            range,
            width,
            look,
            name,
            salt,
        } = self;

        let salt = salt.unwrap_or_else(|| IdSalt::new(name));
        let id = ui.scope_id().with(("number_field", salt));
        let typing = ui.data(|data| data.get_temp::<Digits>(id));
        let mut digits = typing.unwrap_or_else(|| Digits::of(*value));
        let stepped_to = step(ui, id, &mut digits, value, &range);

        let edit = TextEdit::singleline(&mut digits)
            .id(id)
            .align(Align2::RIGHT_CENTER);

        let edit = match width {
            Some(width) => edit.desired_width(width),
            None => edit,
        };

        let response = match look {
            Look::Plain => field(ui, edit, Parts::default()).0,
            Look::Unit(unit) => text_field_with_unit(ui, edit, unit),
            Look::Inset(unit) => inset_field_with_unit(ui, edit, unit),
        };

        describe(ui, &response, name, (*value, &range));

        // `Response::has_focus` also asks for the window's focus, which a
        // screen reader or the headless self-test may focus the field without.
        if ui.memory(|memory| memory.has_focus(id)) {
            // Up and Down stay with the field rather than move the focus.
            let filter = EventFilter {
                horizontal_arrows: true,
                vertical_arrows: true,
                ..EventFilter::default()
            };

            ui.memory_mut(|memory| memory.set_focus_lock_filter(id, filter));
            ui.data_mut(|data| data.insert_temp(id, digits));
            return NumberResponse {
                response,
                commit: stepped_to,
            };
        }

        ui.data_mut(|data| data.remove_temp::<Digits>(id));
        if response.lost_focus() {
            let commit = left(ui, digits.as_str(), value, &range).or(stepped_to);
            return NumberResponse { response, commit };
        }

        NumberResponse {
            response,
            commit: stepped_to,
        }
    }
}

/// What leaving the field with `typed` in it sets. Escape keeps the value,
/// and so does text the user never changed.
fn left(
    ui: &Ui,
    typed: &str,
    value: &mut u32,
    range: &RangeInclusive<u32>,
) -> Option<NumberCommit> {
    let kept = ui.input(|input| input.key_pressed(Key::Escape));
    if kept || typed == value.to_string() {
        return None;
    }

    Some(
        committed(typed, range).map_or(NumberCommit::Cleared, |number| {
            *value = number;
            NumberCommit::Set {
                asked: asked(typed),
                kept: number,
            }
        }),
    )
}

/// Up or Down while the field has the focus, taken before the text sees
/// them, which would move the caret to an end instead.
fn step(
    ui: &Ui,
    id: Id,
    digits: &mut Digits,
    value: &mut u32,
    range: &RangeInclusive<u32>,
) -> Option<NumberCommit> {
    if !ui.memory(|memory| memory.has_focus(id)) {
        return None;
    }

    let step = step_key(ui)?;
    let from = committed(digits.as_str(), range).unwrap_or(*value);
    *value = stepped(from, step, range);
    digits.set(*value);
    Some(NumberCommit::Set {
        asked: *value,
        kept: *value,
    })
}

fn describe(ui: &Ui, response: &Response, name: &str, (value, range): (u32, &RangeInclusive<u32>)) {
    let (low, high) = (f64::from(*range.start()), f64::from(*range.end()));
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_role(Role::SpinButton);
        node.set_label(name);
        node.set_numeric_value(f64::from(value));
        node.set_min_numeric_value(low);
        node.set_max_numeric_value(high);
        node.set_numeric_value_step(1.0);
    });
}

/// The step Up or Down asks for, taken from the input.
fn step_key(ui: &Ui) -> Option<Step> {
    ui.input_mut(|input| {
        if input.consume_key(Modifiers::NONE, Key::ArrowUp) {
            Some(Step::More)
        } else if input.consume_key(Modifiers::NONE, Key::ArrowDown) {
            Some(Step::Less)
        } else {
            None
        }
    })
}

/// `range` with its ends in order, as `clamp` panics on a reversed one.
pub(super) fn ordered(range: RangeInclusive<u32>) -> RangeInclusive<u32> {
    let (start, end) = range.into_inner();
    start.min(end)..=start.max(end)
}

/// One step from `from`, held to `range`.
fn stepped(from: u32, step: Step, range: &RangeInclusive<u32>) -> u32 {
    let next = match step {
        Step::More => from.saturating_add(1),
        Step::Less => from.saturating_sub(1),
    };

    next.clamp(*range.start(), *range.end())
}

/// The number `typed` stands for, held to `range`. `None` when nothing
/// was typed.
fn committed(typed: &str, range: &RangeInclusive<u32>) -> Option<u32> {
    if typed.is_empty() {
        return None;
    }

    Some(asked(typed).clamp(*range.start(), *range.end()))
}

/// Digits past what a u32 holds are more than any range allows.
fn asked(typed: &str) -> u32 {
    typed.parse::<u32>().unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests;
