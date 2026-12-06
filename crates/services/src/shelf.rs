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
    /// The files a reset of the chosen entries copies, once a look at the
    /// home found them.
    looked: Option<Vec<Pending>>,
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
        self.looked = None;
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

    pub fn looked(&self) -> Option<&[Pending]> {
        self.looked.as_deref()
    }

    /// The chosen entries of `catalog`, for a look at which of their files
    /// differ in the home. None while a reset runs or with nothing chosen.
    pub fn look(&mut self, catalog: &SkelCatalog) -> Option<Vec<SkelEntry>> {
        self.looked = None;
        let entries = self.chosen_entries(catalog);

        (!self.resetting && !entries.is_empty()).then_some(entries)
    }

    /// No file differs, so nothing is reset, as the command line says.
    pub fn land_look(&mut self, files: Vec<Pending>) {
        if files.is_empty() {
            self.outcome = Outcome {
                done: true,
                ..Outcome::default()
            };
        }

        self.looked = Some(files);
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

        self.resetting = true;
        Some(entries)
    }

    pub fn finish_reset(&mut self, outcome: Outcome) {
        self.resetting = false;
        self.outcome = outcome;
        self.chosen.clear();
    }

    fn chosen_entries(&self, catalog: &SkelCatalog) -> Vec<SkelEntry> {
        self.rows
            .iter()
            .filter(|row| self.chosen.contains(&row.entry))
            .filter_map(|row| catalog.entry(&row.entry))
            .cloned()
            .collect()
    }
}
