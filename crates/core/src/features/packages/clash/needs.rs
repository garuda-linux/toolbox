//! What a queued install pulls in, against the queued removals and the
//! packages that stay. pacman would install a removed package again, so the
//! removal would not last.

use core::iter;
use std::collections::{BTreeSet, HashSet};

use toolbox_plan::PackageName;

use super::{Joining, Queued, Source};
use crate::features::Refused;
use crate::features::packages::graph::dependency_name;
use crate::features::packages::queue::Refusal;
use crate::features::toggles::Subject;

impl<'a> Queued<'a> {
    /// Refuses a removal of what a queued install needs. A pair `before` held
    /// already is left alone.
    pub(super) fn may_leave(&self, before: &Self) -> Result<(), Refused<Refusal, Subject>> {
        if self.leaving.is_subset(&before.leaving) {
            return Ok(());
        }

        self.joining
            .iter()
            .map(|joining| joining.name)
            .find(|name| self.needs_leaving(name).is_some() && before.needs_leaving(name).is_none())
            .map_or(Ok(()), |name| Err(Refusal::NeededBy.of(name)))
    }

    /// The package that waits for its removal although `package` needs it,
    /// followed through what pacman would pull in with it.
    pub(super) fn needs_leaving(&self, package: &PackageName) -> Option<&PackageName> {
        if self.leaving.is_empty() {
            return None;
        }

        self.pulled_along(package)
            .into_iter()
            .find_map(|pulled| self.leaving.get(pulled))
    }

    /// The first package the install of `package` pulls in that cannot stand
    /// beside an installed one `counts` names, and that installed one.
    /// pacman finds this only at the install, after the removals of the
    /// queue.
    pub(super) fn pulled_rivals(
        &self,
        package: &PackageName,
        counts: impl Fn(&PackageName) -> bool,
    ) -> Option<(&'a PackageName, &'a PackageName)> {
        self.pulled_along(package).into_iter().find_map(|pulled| {
            let joining = Joining {
                name: pulled,
                from: Source::Repository,
            };

            Some((pulled, self.installed_rival(joining, &counts)?))
        })
    }

    /// What pacman installs along with `package`, each package once.
    fn pulled_along(&self, package: &PackageName) -> Vec<&'a PackageName> {
        let Some(links) = self.links else {
            return Vec::new();
        };

        let staying = self.staying();
        let mut seen = BTreeSet::from([package]);
        let mut along = Vec::new();
        let mut open = vec![package];

        while let Some(user) = open.pop() {
            let missing = links
                .needs
                .get(user)
                .into_iter()
                .flatten()
                .filter(|need| !staying.contains(need.as_str()) && !self.joins(need));

            for need in missing {
                if let Some(pulled) = self.pulled_in(need)
                    && seen.insert(pulled)
                {
                    along.push(pulled);
                    open.push(pulled);
                }
            }
        }

        along
    }

    /// The names the installed packages that stay have or provide.
    fn staying(&self) -> HashSet<&'a str> {
        self.graph
            .into_iter()
            .flat_map(|graph| &graph.0)
            .filter(|node| !self.going.contains(&node.name))
            .flat_map(|node| {
                let provided = node.provides.iter().map(|name| dependency_name(name));
                iter::once(node.name.as_str()).chain(provided)
            })
            .collect()
    }

    /// Whether a queued install is or provides `need`.
    fn joins(&self, need: &str) -> bool {
        let provides = |name: &PackageName| {
            self.links
                .and_then(|links| links.providers.get(need))
                .is_some_and(|providers| providers.contains(name))
        };

        self.joining
            .iter()
            .any(|joining| joining.name.as_str() == need || provides(joining.name))
    }

    /// The package pacman takes for `need`: the one of that name, else the
    /// first that provides it.
    fn pulled_in(&self, need: &str) -> Option<&'a PackageName> {
        let links = self.links?;
        let named = PackageName::new(need)
            .ok()
            .and_then(|name| links.needs.get_key_value(&name));

        named.map_or_else(
            || links.providers.get(need)?.first(),
            |(name, _)| Some(name),
        )
    }
}
