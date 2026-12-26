#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};

use toolbox_plan::{PackageName, Toggle};
use toolbox_state::packages::{IndexEntry, InstallReason, LocalNode, PackageIndex};
use toolbox_state::parts::{InstalledPackages, UnreadRepositories};

use super::graph::{Graph, dependency_name};
use crate::domains::Packages;
use crate::features::search::ranked::Rank;
use crate::features::search::{Needle, folded};
use crate::{ChangeSet, Snapshot};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Filter {
    /// What someone asked for by name, without what came along with it.
    #[default]
    Explicit,
    Installed,
    Updates,
    Orphans,
    /// Dependencies that installed packages only list as optional.
    Optional,
    All,
    /// The AUR's own list, which never mixes with the repositories'.
    Aur,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub explicit: usize,
    pub installed: usize,
    pub updates: usize,
    pub orphans: usize,
    pub optional: usize,
    pub all: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct View {
    pub rows: Vec<usize>,
    pub counts: Counts,
}

/// The index with its texts folded once, so a keystroke compares without
/// a new string per package.
#[derive(Clone, Debug, Default)]
pub struct Catalog {
    index: PackageIndex,
    folded: Vec<String>,
    orphans: BTreeSet<PackageName>,
    optional: BTreeMap<PackageName, Vec<PackageName>>,
    /// Every name an installed package provides, with the first package
    /// that does, so a detail page finds a soname without a scan.
    providers: BTreeMap<String, PackageName>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RowState {
    pub installed: bool,
    pub queued: Option<Toggle>,
}

impl Catalog {
    /// Folding every text takes a while for the whole index, so this runs
    /// where the index is read, off the frame.
    pub fn new(mut index: PackageIndex) -> Self {
        index
            .entries
            .sort_by(|left, right| left.name.cmp(&right.name));
        let folded = index
            .entries
            .iter()
            .map(|entry| {
                format!(
                    "{}\n{}",
                    folded(entry.name.as_str()),
                    folded(&entry.description)
                )
            })
            .collect();

        let graph = Graph::new(&index.local);
        let orphans = graph.orphans();
        let optional = graph.optional_only();
        let mut providers = BTreeMap::new();
        for node in &index.local {
            for provided in &node.provides {
                providers
                    .entry(dependency_name(provided).to_owned())
                    .or_insert_with(|| node.name.clone());
            }
        }

        Self {
            index,
            folded,
            orphans,
            optional,
            providers,
        }
    }

    pub fn entries(&self) -> &[IndexEntry] {
        &self.index.entries
    }

    pub fn local(&self) -> &[LocalNode] {
        &self.index.local
    }

    /// The repositories whose packages are not listed.
    pub const fn unread(&self) -> &UnreadRepositories {
        &self.index.unread
    }

    pub fn entry(&self, name: &PackageName) -> Option<&IndexEntry> {
        let entries = &self.index.entries;

        let place = entries
            .binary_search_by(|entry| entry.name.cmp(name))
            .ok()?;

        entries.get(place)
    }

    /// The first installed package that provides `name`.
    pub(crate) fn provider(&self, name: &str) -> Option<&PackageName> {
        self.providers.get(name)
    }

    pub fn optional_for(&self, name: &PackageName) -> &[PackageName] {
        self.optional.get(name).map_or(&[], Vec::as_slice)
    }

    /// Sorted by name.
    pub fn ranked<'a>(
        &'a self,
        needle: &'a Needle,
    ) -> impl Iterator<Item = (Rank, &'a IndexEntry)> + 'a {
        self.index
            .entries
            .iter()
            .zip(&self.folded)
            .filter_map(|(entry, text)| {
                let (name, description) = text.split_once('\n').unwrap_or((text, ""));
                Some((needle.rank_folded(name, description)?, entry))
            })
    }

    pub fn view(&self, filter: Filter, search: &str, updates: &BTreeSet<PackageName>) -> View {
        let needle = Needle::new(search);

        let mut view = View::default();

        for (place, (entry, text)) in self.index.entries.iter().zip(&self.folded).enumerate() {
            if !text.contains(needle.as_str()) {
                continue;
            }

            let installed = entry.installed.is_some();
            let explicit = entry
                .installed
                .as_ref()
                .is_some_and(|local| local.reason == InstallReason::Explicit);

            let update = installed && updates.contains(&entry.name);
            let orphan = self.orphans.contains(&entry.name);
            let optional = self.optional.contains_key(&entry.name);
            let counts = &mut view.counts;
            counts.all += 1;
            counts.explicit += usize::from(explicit);
            counts.installed += usize::from(installed);
            counts.updates += usize::from(update);
            counts.orphans += usize::from(orphan);
            counts.optional += usize::from(optional);

            let shown = match filter {
                Filter::Explicit => explicit,
                Filter::Installed => installed,
                Filter::Updates => update,
                Filter::Orphans => orphan,
                Filter::Optional => optional,
                Filter::All => true,
                Filter::Aur => false,
            };

            if shown {
                view.rows.push(place);
            }
        }

        if !needle.is_empty() {
            view.rows.sort_by_cached_key(|&place| {
                let text = self.folded.get(place).map_or("", String::as_str);
                let (name, description) = text.split_once('\n').unwrap_or((text, ""));
                needle.rank_folded(name, description)
            });
        }

        view
    }
}

pub fn row_state(package: &PackageName, snapshot: &Snapshot, changes: &ChangeSet) -> RowState {
    RowState {
        installed: snapshot
            .part::<InstalledPackages>()
            .is_some_and(|installed| installed.0.contains(package)),
        queued: changes.wish::<Packages>(package).copied(),
    }
}
