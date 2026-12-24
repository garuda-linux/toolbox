//! What packages need and what they cannot stand beside, for the checks a
//! queued install meets.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use toolbox_plan::PackageName;

/// The links between the packages the sync databases offer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OfferedLinks {
    /// The names each package depends on, without versions. A name may be
    /// a package or something one provides.
    pub needs: HashMap<PackageName, Vec<String>>,
    /// The packages that provide a name which is not their own, in the
    /// order of the databases.
    pub providers: HashMap<String, Vec<PackageName>>,
    pub rivals: Rivals,
}

/// The offered packages that conflict with an installed one, in the
/// version it has.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InstalledRivals(pub Rivals);

/// Pairs of packages pacman keeps apart, by `conflicts` and `provides`
/// with their versions. Each pair is listed both ways.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rivals(BTreeMap<PackageName, BTreeSet<PackageName>>);

impl crate::Part for OfferedLinks {}

impl crate::Part for InstalledRivals {}

impl Rivals {
    pub fn contains(&self, one: &PackageName, other: &PackageName) -> bool {
        self.0.get(one).is_some_and(|rivals| rivals.contains(other))
    }
}

impl FromIterator<(PackageName, PackageName)> for Rivals {
    fn from_iter<I>(iter: I) -> Self
    where
        I: IntoIterator<Item = (PackageName, PackageName)>,
    {
        let mut rivals: BTreeMap<PackageName, BTreeSet<PackageName>> = BTreeMap::new();
        for (one, other) in iter {
            rivals.entry(one.clone()).or_default().insert(other.clone());
            rivals.entry(other).or_default().insert(one);
        }

        Self(rivals)
    }
}
