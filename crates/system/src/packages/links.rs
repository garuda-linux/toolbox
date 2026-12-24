//! Which packages conflict, worked out with versions as pacman does it.
//! libalpm answers this only for a transaction it prepares, which this
//! read-only adapter never starts.

#[cfg(test)]
mod tests;

use core::cmp::Ordering;
use std::collections::{BTreeSet, HashMap};

use alpm::{Dep, DepMod, Pkg};
use toolbox_plan::PackageName;
use toolbox_state::packages::{OfferedLinks, Rivals};

/// The facts of one package a conflict is judged by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Node {
    name: PackageName,
    version: String,
    needs: Vec<String>,
    provides: Vec<(String, Option<String>)>,
    conflicts: Vec<Constraint>,
}

/// `foo`, or `foo` with a version it must have.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Constraint {
    name: String,
    version: Option<(DepMod, String)>,
}

/// The places in a list of nodes that have or provide a name.
type Named<'nodes> = HashMap<&'nodes str, BTreeSet<usize>>;

impl Node {
    /// `None` for a name that is no `PackageName`, which no change can name.
    pub fn of(package: &Pkg) -> Option<Self> {
        Some(Self {
            name: PackageName::new(package.name()).ok()?,
            version: package.version().to_string(),
            needs: package
                .depends()
                .iter()
                .map(|dep| dep.name().to_owned())
                .collect(),
            provides: package
                .provides()
                .iter()
                .map(|dep| {
                    (
                        dep.name().to_owned(),
                        dep.version().map(ToString::to_string),
                    )
                })
                .collect(),
            conflicts: package.conflicts().iter().map(Constraint::from).collect(),
        })
    }

    /// Whether this package is or provides what `constraint` names. Something
    /// provided without a version meets no versioned one.
    fn meets(&self, constraint: &Constraint) -> bool {
        let own = self.name.as_str() == constraint.name && constraint.allows(Some(&self.version));

        own || self.provides.iter().any(|(name, version)| {
            *name == constraint.name && constraint.allows(version.as_deref())
        })
    }
}

impl From<&Dep> for Constraint {
    fn from(dep: &Dep) -> Self {
        Self {
            name: dep.name().to_owned(),
            version: dep
                .version()
                .map(|version| (dep.depmod(), version.to_string())),
        }
    }
}

impl Constraint {
    fn allows(&self, version: Option<&str>) -> bool {
        let Some((relation, wanted)) = &self.version else {
            return true;
        };

        let Some(version) = version else {
            return false;
        };

        let order = alpm::vercmp(version, wanted.as_str());
        match relation {
            DepMod::Any => true,
            DepMod::Eq => order == Ordering::Equal,
            DepMod::Ge => order != Ordering::Less,
            DepMod::Le => order != Ordering::Greater,
            DepMod::Gt => order == Ordering::Greater,
            DepMod::Lt => order == Ordering::Less,
        }
    }
}

/// The links between the `offered` packages, each name once.
pub(super) fn offered(offered: &[Node]) -> OfferedLinks {
    let mut providers: HashMap<String, Vec<PackageName>> = HashMap::new();
    for node in offered {
        for (name, _) in &node.provides {
            if name != node.name.as_str() {
                providers
                    .entry(name.clone())
                    .or_default()
                    .push(node.name.clone());
            }
        }
    }

    OfferedLinks {
        needs: offered
            .iter()
            .map(|node| (node.name.clone(), node.needs.clone()))
            .collect(),
        providers,
        rivals: against(offered, offered).collect(),
    }
}

/// The pairs of an offered and an installed package that conflict,
/// whichever of the two says so. A newer version of an installed package is
/// no rival of it.
pub(super) fn between(offered: &[Node], installed: &[Node]) -> Rivals {
    against(offered, installed)
        .chain(against(installed, offered))
        .collect()
}

/// The pairs where a package of `claimants` names one of `others` as its
/// conflict.
fn against<'nodes>(
    claimants: &'nodes [Node],
    others: &'nodes [Node],
) -> impl Iterator<Item = (PackageName, PackageName)> + 'nodes {
    let named = named(others);

    claimants.iter().flat_map(move |node| {
        let rivals: Vec<(PackageName, PackageName)> = node
            .conflicts
            .iter()
            .flat_map(|conflict| {
                named
                    .get(conflict.name.as_str())
                    .into_iter()
                    .flatten()
                    .filter_map(|&at| others.get(at))
                    .filter(|other| other.name != node.name && other.meets(conflict))
            })
            .map(|other| (node.name.clone(), other.name.clone()))
            .collect();

        rivals
    })
}

fn named(nodes: &[Node]) -> Named<'_> {
    let mut named = Named::new();
    for (at, node) in nodes.iter().enumerate() {
        named.entry(node.name.as_str()).or_default().insert(at);
        for (name, _) in &node.provides {
            named.entry(name).or_default().insert(at);
        }
    }

    named
}
