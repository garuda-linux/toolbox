//! The renders of both SVG loaders, one per file and drawn size.

use std::collections::HashMap;

use egui::load::SizeHint;

pub(super) struct SizedCache<T> {
    files: HashMap<String, HashMap<SizeHint, T>>,
}

impl<T> Default for SizedCache<T> {
    fn default() -> Self {
        Self {
            files: HashMap::new(),
        }
    }
}

impl<T> SizedCache<T> {
    pub(super) fn get_mut(&mut self, uri: &str, size: SizeHint) -> Option<&mut T> {
        self.files.get_mut(uri)?.get_mut(&size)
    }

    pub(super) fn insert(&mut self, uri: &str, size: SizeHint, entry: T) {
        match self.files.get_mut(uri) {
            Some(sizes) => {
                sizes.insert(size, entry);
            }
            None => {
                self.files
                    .insert(uri.to_owned(), HashMap::from([(size, entry)]));
            }
        }
    }

    pub(super) fn forget(&mut self, uri: &str) {
        self.files.remove(uri);
    }

    pub(super) fn clear(&mut self) {
        self.files.clear();
    }

    pub(super) fn entries(&self) -> impl Iterator<Item = &T> {
        self.files.values().flat_map(HashMap::values)
    }

    /// Of a file drawn at several sizes only those `used` in the last pass
    /// stay, as a zoom or a resized window would keep every size otherwise.
    /// An entry without a pass (a render still running) stays too.
    pub(super) fn end_pass(&mut self, pass_index: u64, used: impl Fn(&T) -> Option<u64>) {
        self.files.retain(|_uri, sizes| {
            if sizes.len() >= 2 {
                sizes.retain(|_size, entry| {
                    used(entry).is_none_or(|pass| pass_index <= pass.saturating_add(1))
                });
            }

            !sizes.is_empty()
        });
    }
}
