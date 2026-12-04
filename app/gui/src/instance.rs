//! The bus calls [`Arrivals`] on its own threads. An arrival goes over the
//! command bus and wakes the frame.

mod claim;
mod queue;
#[cfg(test)]
mod tests;

use std::sync::OnceLock;

use crossbeam_channel::{Receiver, Sender};
use toolbox_instance::activation::Activation;
use toolbox_instance::bus::queue::Ask;
use toolbox_state::diagnostics::Selection;

pub use self::claim::{Single, claim};
use crate::command::{AppCommand, CommandSender};
use crate::page::PageId;

/// Questions the app has not answered yet. Any process of the session can
/// call, and each edit may carry 256 KiB, so a flood is refused instead of
/// parked.
pub const WAITING_ASKS: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Arrival {
    pub opens: Opens,
    pub front: Front,
}

/// What a start asks the window to show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Opens {
    Window,
    Page(PageId),
    /// The Diagnostics page with this collection, the only page action.
    Collect(Selection),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Front {
    /// The window was opened for this start and is in front already.
    Raised,
    /// The app asks for focus and attention.
    Behind,
}

pub struct Arrivals {
    commands: CommandSender,
    ctx: OnceLock<egui::Context>,
    /// Questions about the queue from commands, answered by the app's
    /// logic, which owns the queue.
    asks: (Sender<Ask>, Receiver<Ask>),
}

impl core::fmt::Debug for Arrivals {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Arrivals").finish_non_exhaustive()
    }
}

impl Arrival {
    /// `activation` with its page and action checked against this app.
    /// What it does not know is dropped, the window still comes up.
    pub fn of(activation: &Activation, front: Front) -> Self {
        let Some(open) = &activation.open else {
            return Self {
                opens: Opens::Window,
                front,
            };
        };

        let page = open.page.as_str().parse::<PageId>().ok();
        if page.is_none() {
            tracing::warn!("another start asked for a page this app does not have");
        }

        let collection = open
            .action
            .as_ref()
            .filter(|_| page == Some(PageId::Diagnostics))
            .and_then(|name| name.as_str().parse::<Selection>().ok());

        let opens = match (page, collection) {
            (_, Some(selection)) => Opens::Collect(selection),
            (Some(page), None) => Opens::Page(page),
            (None, None) => Opens::Window,
        };

        Self { opens, front }
    }
}

impl Arrivals {
    #[must_use = "the arrivals do nothing until the bus calls them"]
    pub fn new(commands: CommandSender) -> Self {
        Self {
            commands,
            ctx: OnceLock::new(),
            asks: crossbeam_channel::bounded(WAITING_ASKS),
        }
    }

    /// The window's context, which an arrival wakes. Arrivals before it
    /// wait in the command bus.
    pub fn set_context(&self, ctx: egui::Context) {
        if self.ctx.set(ctx).is_err() {
            tracing::debug!("the arrivals had a context already");
        }
    }
}

impl toolbox_instance::bus::Arrivals for Arrivals {
    fn arrive(&self, activation: Activation) {
        let arrival = Arrival::of(&activation, Front::Behind);
        tracing::info!("another start asked for {:?}", arrival.opens);
        self.commands.send(AppCommand::Activated(arrival));

        if let Some(ctx) = self.ctx.get() {
            ctx.request_repaint();
        }
    }
}
