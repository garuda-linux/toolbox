use std::collections::{BTreeMap, BTreeSet};

use toolbox_plan::PackageName;
use toolbox_state::packages::{InstallReason, LocalNode};

use super::{Graph, dependency_name};

fn name(text: &str) -> PackageName {
    PackageName::new(text).unwrap_or_else(|error| panic!("{text}: {error}"))
}

fn node(text: &str, reason: InstallReason, depends: &[&str], provides: &[&str]) -> LocalNode {
    LocalNode {
        name: name(text),
        depends: depends.iter().map(|&dep| dep.to_owned()).collect(),
        provides: provides.iter().map(|&dep| dep.to_owned()).collect(),
        optional: Vec::new(),
        reason,
    }
}

fn explicit(text: &str, depends: &[&str]) -> LocalNode {
    node(text, InstallReason::Explicit, depends, &[])
}

fn dependency(text: &str, depends: &[&str]) -> LocalNode {
    node(text, InstallReason::Dependency, depends, &[])
}

fn names(texts: &[&str]) -> Vec<PackageName> {
    texts.iter().map(|text| name(text)).collect()
}

#[test]
fn a_dependency_string_names_the_package_before_its_version() {
    assert_eq!(dependency_name("glibc>=2.40"), "glibc");
    assert_eq!(dependency_name("libfoo.so=1-64"), "libfoo.so");
    assert_eq!(dependency_name("python<3.14"), "python");
    assert_eq!(dependency_name("sh"), "sh");
}

#[test]
fn removal_takes_the_dependencies_nothing_else_needs() {
    let local = [
        explicit("gimp", &["babl>=0.1", "gegl"]),
        dependency("babl", &[]),
        dependency("gegl", &["babl"]),
        explicit("inkscape", &[]),
    ];

    assert_eq!(
        Graph::new(&local).takes_along(&names(&["gimp"])),
        names(&["babl", "gegl"])
    );
}

#[test]
fn a_dependency_another_package_still_needs_stays() {
    let local = [
        explicit("gimp", &["gegl", "glib2"]),
        dependency("gegl", &[]),
        dependency("glib2", &[]),
        explicit("gtk3", &["glib2"]),
    ];

    assert_eq!(
        Graph::new(&local).takes_along(&names(&["gimp"])),
        names(&["gegl"])
    );
}

#[test]
fn an_explicitly_installed_dependency_stays() {
    let local = [explicit("gimp", &["gegl"]), explicit("gegl", &[])];

    assert_eq!(Graph::new(&local).takes_along(&names(&["gimp"])).len(), 0);
}

#[test]
fn a_dependency_met_through_provides_goes_with_its_last_user() {
    let local = [
        explicit("ffmpeg", &["libva.so=2-64"]),
        node("libva", InstallReason::Dependency, &[], &["libva.so=2-64"]),
    ];

    assert_eq!(
        Graph::new(&local).takes_along(&names(&["ffmpeg"])),
        names(&["libva"])
    );
}

#[test]
fn packages_removed_together_do_not_keep_each_other() {
    let local = [
        explicit("a", &["shared"]),
        explicit("b", &["shared"]),
        dependency("shared", &[]),
    ];

    assert_eq!(
        Graph::new(&local).takes_along(&names(&["a", "b"])),
        names(&["shared"])
    );
    assert_eq!(Graph::new(&local).takes_along(&names(&["a"])).len(), 0);
}

#[test]
fn a_dependency_cycle_goes_as_a_whole() {
    let local = [
        explicit("app", &["left"]),
        dependency("left", &["right"]),
        dependency("right", &["left"]),
    ];

    assert_eq!(
        Graph::new(&local).takes_along(&names(&["app"])),
        names(&["left", "right"])
    );
}

#[test]
fn orphans_are_dependencies_nothing_requires() {
    let local = [
        explicit("gimp", &["gegl"]),
        dependency("gegl", &[]),
        dependency("leftover", &["libleft"]),
        dependency("libleft", &[]),
        explicit("unused", &[]),
    ];

    assert_eq!(
        Graph::new(&local).orphans(),
        BTreeSet::from([name("leftover")]),
        "pacman -Qdt lists only the top of an unused chain"
    );
}

#[test]
fn a_package_required_through_what_it_provides_is_no_orphan() {
    let local = [
        explicit("bash-completion", &["sh"]),
        node("dash", InstallReason::Dependency, &[], &["sh"]),
    ];

    assert_eq!(Graph::new(&local).orphans().len(), 0);
}

#[test]
fn the_packages_that_need_a_package_are_named_by_name() {
    let local = [
        explicit("gimp", &["gegl>=0.4", "glib2"]),
        explicit("inkscape", &["glib2"]),
        dependency("gegl", &["glib2"]),
        dependency("glib2", &[]),
    ];

    assert_eq!(
        Graph::new(&local).required_by(&name("glib2")),
        names(&["gegl", "gimp", "inkscape"])
    );
    assert_eq!(Graph::new(&local).required_by(&name("gimp")), names(&[]));
    assert_eq!(Graph::new(&local).required_by(&name("kate")), names(&[]));
}

#[test]
fn a_package_needed_through_what_it_provides_names_its_users() {
    let local = [
        explicit("bash", &[]),
        node("dash", InstallReason::Explicit, &[], &["sh"]),
        explicit("makepkg", &["sh"]),
    ];

    assert_eq!(Graph::new(&local).required_by(&name("bash")), names(&[]));
    assert_eq!(
        Graph::new(&local).required_by(&name("dash")),
        names(&["makepkg"])
    );
}

fn listing_as_optional(text: &str, optional: &[&str]) -> LocalNode {
    LocalNode {
        optional: optional.iter().map(|&dep| dep.to_owned()).collect(),
        ..explicit(text, &[])
    }
}

#[test]
fn a_dependency_only_listed_as_optional_is_no_orphan_but_optional() {
    let local = [
        listing_as_optional("yt-dlp", &["atomicparsley", "ffmpeg"]),
        listing_as_optional("mpv", &["yt-dlp"]),
        dependency("atomicparsley", &[]),
        dependency("leftover", &[]),
    ];

    assert_eq!(
        Graph::new(&local).orphans(),
        BTreeSet::from([name("leftover")])
    );
    assert_eq!(
        Graph::new(&local).optional_only(),
        BTreeMap::from([(name("atomicparsley"), names(&["yt-dlp"]))]),
        "an explicit package and a missing one are neither"
    );
}

#[test]
fn a_required_dependency_is_not_optional_only() {
    let local = [
        explicit("gimp", &["gegl"]),
        listing_as_optional("darktable", &["gegl", "dash"]),
        dependency("gegl", &[]),
        node("dash", InstallReason::Dependency, &[], &["sh"]),
        listing_as_optional("inkscape", &["sh"]),
    ];

    assert_eq!(Graph::new(&local).orphans().len(), 0);
    assert_eq!(
        Graph::new(&local).optional_only(),
        BTreeMap::from([(name("dash"), names(&["darktable", "inkscape"]))]),
        "an optional dependency resolves through what provides it, as a required one does"
    );
}
