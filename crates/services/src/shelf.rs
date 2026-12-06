//! The Maintenance page's choice of settings files to reset from
//! `/etc/skel`, and whether a reset runs. Page state, so it lives here and
//! not in `toolbox-system`, which only reads and copies the files.

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;

use toolbox_catalog::{SkelCatalog, SkelEntry};
use toolbox_plan::{EntryId, Toggle};
use toolbox_system::skel::shelf::{Outcome, Pending, SkelRow};

#[derive(Debug, Default)]
pub struct Shelf {
    rows: Vec<SkelRow>,
    chosen: BTreeSet<EntryId>,
    resetting: bool,
    outcome: Outcome,
    question: Question,
    /// The newest look. Every change of the choice raises it, so a look
    /// that lands later is dropped.
    look: Look,
}

/// The question before a reset.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Question {
    #[default]
    Idle,
    /// The look at the home runs.
    Looking,
    /// The files a reset of the chosen entries copies.
    Found(Vec<Pending>),
}

/// Which look at the home a result belongs to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Look(u64);

/// The look at the home ended without an answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LookFailed;

impl Shelf {
    /// Offers `rows` from now on. A chosen entry that is gone is forgotten.
    pub fn stock(&mut self, rows: Vec<SkelRow>) {
        self.close_question();
        self.chosen
            .retain(|entry| rows.iter().any(|row| row.entry == *entry));
        self.rows = rows;
    }

    pub fn rows(&self) -> &[SkelRow] {
        &self.rows
    }

    /// Also clears the last reset's outcome, as its banner would speak of
    /// an older choice.
    pub fn choose(&mut self, entry: &EntryId, wish: Toggle) {
        self.outcome = Outcome::default();
        self.close_question();
        let on = wish.is_on();
        if !on {
            self.chosen.remove(entry);
            return;
        }

        if self.rows.iter().any(|row| row.entry == *entry) {
            self.chosen.insert(entry.clone());
        }
    }

    pub fn is_chosen(&self, entry: &EntryId) -> bool {
        self.chosen.contains(entry)
    }

    pub fn chosen_count(&self) -> usize {
        self.chosen.len()
    }

    pub const fn question(&self) -> &Question {
        &self.question
    }

    /// Asks before a reset: the chosen entries of `catalog`, for a look at
    /// which of their files differ in the home. None while a reset runs or
    /// with nothing chosen. Also clears the last reset's outcome.
    pub fn look(&mut self, catalog: &SkelCatalog) -> Option<(Look, Vec<SkelEntry>)> {
        self.outcome = Outcome::default();
        self.close_question();
        let entries = self.chosen_entries(catalog);
        if self.resetting || entries.is_empty() {
            return None;
        }

        self.question = Question::Looking;
        Some((self.look, entries))
    }

    /// No file differs, so nothing is reset and nothing asked, as the
    /// command line says. A failed look names the chosen entries as not
    /// reset. A stale `look` is dropped.
    pub fn land_look(&mut self, look: Look, files: Result<Vec<Pending>, LookFailed>) {
        if look != self.look || self.question != Question::Looking {
            return;
        }

        self.question = Question::Idle;
        match files {
            Ok(files) if files.is_empty() => {
                self.outcome = Outcome {
                    done: true,
                    ..Outcome::default()
                };
            }
            Ok(files) => self.question = Question::Found(files),
            Err(LookFailed) => {
                self.outcome = Outcome {
                    done: true,
                    failed: self.chosen_rows().map(|row| row.name.clone()).collect(),
                    ..Outcome::default()
                };
            }
        }
    }

    /// Drops the question and the look under way.
    pub fn close_question(&mut self) {
        self.question = Question::Idle;
        self.look = Look(self.look.0.wrapping_add(1));
    }

    /// The question as a look leaves it, for a page test: still looking
    /// without `files`.
    #[cfg(any(test, feature = "testing"))]
    pub fn asked(&mut self, files: Option<Vec<Pending>>) {
        self.outcome = Outcome::default();
        self.question = Question::Looking;
        if let Some(files) = files {
            self.land_look(self.look, Ok(files));
        }
    }

    pub const fn outcome(&self) -> &Outcome {
        &self.outcome
    }

    pub const fn resetting(&self) -> bool {
        self.resetting
    }

    /// The chosen entries of `catalog`, for the reset that starts with
    /// this call. None while one runs or with nothing chosen.
    pub fn begin_reset(&mut self, catalog: &SkelCatalog) -> Option<Vec<SkelEntry>> {
        let entries = self.chosen_entries(catalog);

        if self.resetting || entries.is_empty() {
            return None;
        }

        self.close_question();
        self.resetting = true;
        Some(entries)
    }

    pub fn finish_reset(&mut self, outcome: Outcome) {
        self.resetting = false;
        self.outcome = outcome;
        self.chosen.clear();
    }

    fn chosen_rows(&self) -> impl Iterator<Item = &SkelRow> {
        self.rows
            .iter()
            .filter(|row| self.chosen.contains(&row.entry))
    }

    fn chosen_entries(&self, catalog: &SkelCatalog) -> Vec<SkelEntry> {
        self.chosen_rows()
            .filter_map(|row| catalog.entry(&row.entry))
            .cloned()
            .collect()
    }
}
