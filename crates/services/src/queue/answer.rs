//! The window's answers to commands that ask about its queue over the
//! session bus.

#[cfg(test)]
mod tests;

use toolbox_core::domains;
use toolbox_instance::bus::queue::{Answered, Question, Refusal};
use toolbox_state::Snapshot;

use super::Queue;
use super::edit::QueueEdit;

/// What the Console does while a command asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Console {
    Idle,
    /// A change queued now could be dropped as done once the plan
    /// succeeds.
    Applying,
}

impl Queue {
    /// # Errors
    ///
    /// [`Refusal::Busy`] for an edit while the Console applies,
    /// [`Refusal::Invalid`] for one that does not parse.
    pub fn answer(
        &mut self,
        question: Question,
        console: Console,
        snapshot: &Snapshot,
    ) -> Result<Answered, Refusal> {
        match question {
            Question::Changes => serde_json::to_string(&self.changes.to_saved())
                .map(Answered::Changes)
                .map_err(|error| {
                    tracing::warn!("the queue could not be told: {error}");
                    Refusal::Invalid
                }),
            Question::Edit(_) if console == Console::Applying => Err(Refusal::Busy),
            Question::Edit(text) => {
                let domains = domains::all().map_err(|error| {
                    tracing::error!("the change domains are broken: {error}");
                    Refusal::Invalid
                })?;

                let edit = QueueEdit::parse(&text, &domains).map_err(|invalid| {
                    tracing::warn!("refused a queue edit from a command: {invalid}");
                    Refusal::Invalid
                })?;

                tracing::info!(
                    "a command takes back {} and queues {} changes",
                    edit.remove.len(),
                    edit.add.len()
                );
                self.take(&edit, &domains, snapshot);
                Ok(Answered::Edited)
            }
        }
    }
}
