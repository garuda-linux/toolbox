//! An estimate for the question before a removal. pacman works out the real set
//! itself and lists it in the Console.

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet, HashMap};

use toolbox_plan::PackageName;
use toolbox_state::packages::{InstallReason, LocalNode};

const VERSION_MARKS: [char; 3] = ['<', '>', '='];

/// The installed packages as links between them, built once for the
/// questions asked of one list.
#[derive(Debug)]
pub struct Graph<'local> {
    local: &'local [LocalNode],
    by_name: HashMap<&'local str, usize>,
    needs: Vec<BTreeSet<usize>>,
    users: Vec<BTreeSet<usize>>,
    /// For each package, the packages that list it as optional.
    optional_users: Vec<BTreeSet<usize>>,
}

impl<'local> Graph<'local> {
    pub fn new(local: &'local [LocalNode]) -> Self {
        let by_name: HashMap<&str, usize> = local
            .iter()
            .enumerate()
            .map(|(index, node)| (node.name.as_str(), index))
            .collect();

        let mut providers: HashMap<&str, Vec<usize>> = HashMap::new();
        for (index, node) in local.iter().enumerate() {
            for provided in &node.provides {
                providers
                    .entry(dependency_name(provided))
                    .or_default()
                    .push(index);
            }
        }

        let resolve = |dependency: &str| resolve(&by_name, &providers, dependency);

        let needs: Vec<BTreeSet<usize>> = local
            .iter()
            .enumerate()
            .map(|(index, node)| {
                node.depends
                    .iter()
                    .flat_map(|dependency| resolve(dependency))
                    .copied()
                    .filter(|&needed| needed != index)
                    .collect()
            })
            .collect();

        let users = users_of(&needs, local.len());
        let wanted: Vec<BTreeSet<usize>> = local
            .iter()
            .enumerate()
            .map(|(index, node)| {
                node.optional
                    .iter()
                    .flat_map(|dependency| resolve(dependency))
                    .copied()
                    .filter(|&wanted| wanted != index)
                    .collect()
            })
            .collect();

        let optional_users = users_of(&wanted, local.len());

        Self {
            local,
            by_name,
            needs,
            users,
            optional_users,
        }
    }

    fn users_of(&self, package: usize) -> impl Iterator<Item = &usize> {
        self.users.get(package).into_iter().flatten()
    }

    fn optional_users_of(&self, package: usize) -> impl Iterator<Item = &usize> {
        self.optional_users.get(package).into_iter().flatten()
    }

    /// Pulled in as a dependency, and no installed package requires it.
    fn unneeded(&self, package: usize) -> bool {
        self.pulled_in(package) && self.users_of(package).next().is_none()
    }

    fn pulled_in(&self, package: usize) -> bool {
        self.local
            .get(package)
            .is_some_and(|node| node.reason == InstallReason::Dependency)
    }

    fn reachable_dependencies(&self, from: &BTreeSet<usize>) -> BTreeSet<usize> {
        let mut found = BTreeSet::new();
        let mut open: Vec<usize> = from.iter().copied().collect();

        while let Some(package) = open.pop() {
            for &needed in self.needs.get(package).into_iter().flatten() {
                if self.pulled_in(needed) && !from.contains(&needed) && found.insert(needed) {
                    open.push(needed);
                }
            }
        }

        found
    }
}
impl Graph<'_> {
    /// What a removal of `targets` takes along, sorted by name: the
    /// dependencies they pulled in that no package outside the removal
    /// needs, followed through their own dependencies.
    pub fn takes_along(&self, targets: &[PackageName]) -> Vec<PackageName> {
        let (graph, local) = (self, self.local);
        let removed: BTreeSet<usize> = targets
            .iter()
            .filter_map(|target| graph.by_name.get(target.as_str()).copied())
            .collect();

        let mut along = graph.reachable_dependencies(&removed);

        // Drop what something that stays needs, until nothing changes: a
        // package kept keeps its own dependencies too.
        loop {
            let kept: Vec<usize> = along
                .iter()
                .copied()
                .filter(|&candidate| {
                    graph
                        .users_of(candidate)
                        .any(|user| !removed.contains(user) && !along.contains(user))
                })
                .collect();

            if kept.is_empty() {
                break;
            }

            for package in kept {
                along.remove(&package);
            }
        }

        let mut names: Vec<PackageName> = along
            .into_iter()
            .filter_map(|index| local.get(index).map(|node| node.name.clone()))
            .collect();

        names.sort();

        names
    }

    /// The installed packages that need `package`, sorted by name. pacman
    /// does not remove a package they need while they stay.
    pub fn required_by(&self, package: &PackageName) -> Vec<PackageName> {
        let Some(&index) = self.by_name.get(package.as_str()) else {
            return Vec::new();
        };

        let mut names: Vec<PackageName> = self
            .users_of(index)
            .filter_map(|&user| self.local.get(user).map(|node| node.name.clone()))
            .collect();

        names.sort();
        names
    }

    /// As `pacman -Qdtt` lists them.
    pub fn orphans(&self) -> BTreeSet<PackageName> {
        self.local
            .iter()
            .enumerate()
            .filter(|(index, _)| {
                self.unneeded(*index) && self.optional_users_of(*index).next().is_none()
            })
            .map(|(_, node)| node.name.clone())
            .collect()
    }

    /// With [`Graph::orphans`] they make what `pacman -Qdt` lists.
    pub(crate) fn optional_only(&self) -> BTreeMap<PackageName, Vec<PackageName>> {
        self.local
            .iter()
            .enumerate()
            .filter(|(index, _)| self.unneeded(*index))
            .filter_map(|(index, node)| {
                let mut by: Vec<PackageName> = self
                    .optional_users_of(index)
                    .filter_map(|&user| self.local.get(user).map(|user| user.name.clone()))
                    .collect();

                by.sort();

                (!by.is_empty()).then(|| (node.name.clone(), by))
            })
            .collect()
    }
}

pub fn dependency_name(dependency: &str) -> &str {
    dependency
        .split_once(VERSION_MARKS)
        .map_or(dependency, |(name, _)| name)
}

/// The packages `dependency` names. A package of the very name wins over
/// the ones that provide it, as libalpm looks it up first.
fn resolve<'map>(
    by_name: &'map HashMap<&str, usize>,
    providers: &'map HashMap<&str, Vec<usize>>,
    dependency: &str,
) -> &'map [usize] {
    let wanted = dependency_name(dependency);

    by_name.get(wanted).map_or_else(
        || providers.get(wanted).map_or(&[][..], Vec::as_slice),
        core::slice::from_ref,
    )
}

/// The other side of `edges`: for each package, the ones that point at it.
fn users_of(edges: &[BTreeSet<usize>], count: usize) -> Vec<BTreeSet<usize>> {
    let mut users = vec![BTreeSet::new(); count];
    for (user, pointed) in edges.iter().enumerate() {
        for &package in pointed {
            if let Some(of) = users.get_mut(package) {
                of.insert(user);
            }
        }
    }

    users
}
