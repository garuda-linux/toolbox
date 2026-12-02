//! The Maintenance page's choice of settings files to reset from
//! `/etc/skel`, and whether a reset runs. Page state, so it lives here and
//! not in `toolbox-system`, which only reads and copies the files.

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;

use toolbox_catalog::{SkelCatalog, SkelEntry};
use toolbox_plan::{EntryId, Toggle};
use toolbox_system::skel::shelf::{Outcome, SkelRow};

#[derive(Debug, Default)]
pub struct Shelf {
    rows: Vec<SkelRow>,
    chosen: BTreeSet<EntryId>,
    resetting: bool,
    outcome: Outcome,
}

impl Shelf {
    /// Offers `rows` from now on. A chosen entry that is gone is forgotten.
    pub fn stock(&mut self, rows: Vec<SkelRow>) {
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

    pub fn chosen_targets(&self) -> Vec<String> {
        self.chosen_rows()
            .flat_map(|row| row.targets.iter().cloned())
            .collect()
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
        let entries: Vec<_> = self
            .chosen_rows()
            .filter_map(|row| catalog.entry(row.entry.as_str()))
            .cloned()
            .collect();

        if self.resetting || entries.is_empty() {
            return None;
        }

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
}
