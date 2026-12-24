//! A page's last refused click: why, and what it was about. It stays on
//! the page until dismissed, a later click on that page is queued, the
//! user leaves the page or the queue or the system no longer refuses it.

#[cfg(test)]
mod tests;

use std::borrow::Cow;

use toolbox_core::ChangeSet;
pub use toolbox_core::features::Refused;
use toolbox_core::features::{RefusalText, protection_text_id, toggles};
use toolbox_services::queue::clicked::on_copy;

use crate::command::AppCommand;
use crate::i18n;
use crate::i18n::Arg;
use crate::page_service::Handled;

/// The text of a refusal, in the window's language.
pub trait Shown {
    fn text(&self, ctx: &egui::Context) -> Cow<'static, str> {
        self.text_with(ctx, &[])
    }

    /// With the placeables a text needs beside `$name`, such as the
    /// `$why` of a protected package.
    fn text_with<'a>(
        &'a self,
        ctx: &egui::Context,
        more: &[(&'static str, Arg<'a>)],
    ) -> Cow<'static, str>;
}

/// What a text names as `$name`. `()` names nothing, as the texts of
/// Boot Repair.
pub trait Subject {
    fn name(&self) -> Option<&str>;
}

impl Subject for String {
    fn name(&self) -> Option<&str> {
        Some(self)
    }
}

/// A switch names the package, the account or the entry its rule is about.
impl Subject for toggles::Subject {
    fn name(&self) -> Option<&str> {
        Some(self.as_str())
    }
}

impl Subject for () {
    fn name(&self) -> Option<&str> {
        None
    }
}

/// A protected package's text also names why it stays, as `$why`.
impl<R: RefusalText, S: Subject> Shown for Refused<R, S> {
    fn text_with<'a>(
        &'a self,
        ctx: &egui::Context,
        more: &[(&'static str, Arg<'a>)],
    ) -> Cow<'static, str> {
        let why = self
            .refusal
            .protection()
            .map(|why| i18n::text(ctx, protection_text_id(why)));

        let mut args: Vec<_> = self
            .subject
            .name()
            .map(|name| ("name", Arg::from(name)))
            .into_iter()
            .chain(why.as_deref().map(|why| ("why", Arg::from(why))))
            .collect();

        args.extend_from_slice(more);
        self.refusal
            .text_id()
            .map_or_else(Cow::default, |id| i18n::text_with(ctx, id, &args))
    }
}

/// Why a page's last click was refused, with the click when the queue
/// refused it, so it can be asked again.
#[derive(Debug)]
pub struct Slot<T> {
    why: Option<T>,
    click: Option<AppCommand>,
}

/// Nothing refused.
impl<T> Default for Slot<T> {
    fn default() -> Self {
        Self {
            why: None,
            click: None,
        }
    }
}

impl<T> Slot<T> {
    pub const fn get(&self) -> Option<&T> {
        self.why.as_ref()
    }

    /// For a reason the queue has no part in, or none.
    pub fn set(&mut self, why: Option<T>) {
        *self = Self { why, click: None };
    }

    pub fn refuse(&mut self, why: T, click: AppCommand) {
        *self = Self {
            why: Some(why),
            click: Some(click),
        };
    }
}

/// A [`Slot`] of any page, for what App does with all of them.
pub trait AnySlot {
    fn clear(&mut self);

    /// The click to ask again once the queue or the system changed.
    fn click(&self) -> Option<AppCommand>;
}

impl<T> AnySlot for Slot<T> {
    fn clear(&mut self) {
        self.set(None);
    }

    fn click(&self) -> Option<AppCommand> {
        self.click.clone()
    }
}

/// The shape of most clicks: `click` against a copy of `changes`. Taken,
/// its edit goes to the queue and the page's refusal goes. Refused, the
/// queue stays and `slot` names why and `subject`. `command` is the one
/// that asks it again.
pub fn queue_or_refuse<R, S>(
    slot: &mut Slot<Refused<R, S>>,
    (command, subject): (AppCommand, S),
    changes: &ChangeSet,
    click: impl FnOnce(&mut ChangeSet) -> Result<(), R>,
) -> Handled {
    queue_or_keep(slot, command, changes, |changes| {
        click(changes).map_err(|refusal| Refused::new(refusal, subject))
    })
}

pub fn queue(changes: &ChangeSet, click: impl FnOnce(&mut ChangeSet)) -> Handled {
    Handled::edit(on_copy(changes, click).0)
}

/// [`queue_or_refuse`] for a rule that names its own subject, such as a
/// protected dependency a removal would take along.
pub fn queue_or_keep<R, S>(
    slot: &mut Slot<Refused<R, S>>,
    command: AppCommand,
    changes: &ChangeSet,
    click: impl FnOnce(&mut ChangeSet) -> Result<(), Refused<R, S>>,
) -> Handled {
    let (edit, result) = on_copy(changes, click);
    match result {
        Ok(()) => {
            slot.set(None);
            Handled::edit(edit)
        }
        Err(refused) => {
            slot.refuse(refused, command);
            Handled::taken()
        }
    }
}
