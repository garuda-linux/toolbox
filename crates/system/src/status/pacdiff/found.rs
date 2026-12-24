//! The copies among a self-test's own config files, which `pacdiff -o`
//! cannot list, as it reads the real system's pacman database.

use std::path::PathBuf;

use toolbox_plan::COPY_SUFFIXES;

use super::MergeSource;
use crate::error::ProbeError;
use crate::files;

const FOLDER: &str = "etc";

/// Lists the copies directly in `etc` below `root`, as `/etc/<name>`.
#[derive(Debug)]
pub struct FoundCopies {
    root: PathBuf,
}

impl FoundCopies {
    #[must_use = "the adapter does nothing until asked"]
    pub const fn new(root: PathBuf) -> Self {
        Self { root }
    }
}

impl MergeSource for FoundCopies {
    fn waiting(&self) -> Result<Vec<PathBuf>, ProbeError> {
        let mut copies: Vec<PathBuf> = files::entries(&self.root.join(FOLDER))?
            .into_iter()
            .filter_map(|entry| entry.file_name().into_string().ok())
            .filter(|name| {
                COPY_SUFFIXES
                    .iter()
                    .any(|(suffix, _)| name.ends_with(suffix))
            })
            .map(|name| PathBuf::from(format!("/{FOLDER}/{name}")))
            .collect();

        copies.sort();
        Ok(copies)
    }
}
