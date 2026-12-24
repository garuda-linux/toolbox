use toolbox_plan::PackageName;
use toolbox_state::packages::InstalledRivals;

use crate::ProbeError;
use crate::packages::tests::fixture::{GIMP, System};
use crate::packages::{Libalpm, PackageSource as _};

fn name(text: &str) -> PackageName {
    PackageName::new(text).unwrap()
}

/// The blocks a `desc` of a repository adds for its links.
fn block(key: &str, lines: &[&str]) -> String {
    format!("%{key}%\n{}\n\n", lines.join("\n"))
}

#[test]
fn offered_packages_conflict_by_name_and_by_what_they_provide() {
    let system = System::new(&["extra"]);
    let podman = format!(
        "{}{}",
        block("CONFLICTS", &["docker"]),
        block("PROVIDES", &["docker"])
    );

    system.sync_full(
        "extra",
        &[
            ("docker", "1:28-1", ""),
            ("docker-git", "28-1", &block("PROVIDES", &["docker=28"])),
            ("podman-docker", "5-1", &podman),
            ("vlc", "3-1", ""),
        ],
    );
    system.install(&["bash"]);

    let alpm = Libalpm::with_config(system.config());
    let (offered, installed) = alpm.scan().links().unwrap();
    let rivals = |one: &str, other: &str| offered.rivals.contains(&name(one), &name(other));

    assert!(rivals("podman-docker", "docker"));
    assert!(rivals("docker", "podman-docker"));
    assert!(rivals("podman-docker", "docker-git"));
    assert!(!rivals("docker", "docker-git"));
    assert!(!rivals("podman-docker", "podman-docker"));
    assert_eq!(installed, InstalledRivals::default());
}

#[test]
fn a_versioned_conflict_counts_only_for_the_versions_it_names() {
    let system = System::new(&["extra"]);
    system.sync_full(
        "extra",
        &[
            ("old", "1-1", ""),
            ("new", "3-1", ""),
            ("unsaid", "1-1", &block("PROVIDES", &["old"])),
            ("split", "2-1", &block("CONFLICTS", &["old<2", "new<2"])),
        ],
    );
    system.install(&["bash"]);

    let alpm = Libalpm::with_config(system.config());
    let (offered, _) = alpm.scan().links().unwrap();
    let rivals = |other: &str| offered.rivals.contains(&name("split"), &name(other));

    assert!(rivals("old"));
    assert!(!rivals("new"));
    assert!(!rivals("unsaid"));
}

/// The installed gimp is captured, the conflict is added to its copy.
#[test]
fn an_installed_package_conflicts_in_the_version_it_has() {
    let system = System::new(&["extra"]);
    system.install_captured(&[GIMP]);
    system.append_desc(GIMP, &format!("\n{}", block("CONFLICTS", &["gimp-devel"])));
    system.sync_full(
        "extra",
        &[
            ("gimp", "3.4-1", ""),
            ("gimp-devel", "3.3-1", ""),
            ("gimp-next", "1-1", &block("CONFLICTS", &["gimp<3.3"])),
            ("gimp-late", "1-1", &block("CONFLICTS", &["gimp>=3.3"])),
        ],
    );

    let alpm = Libalpm::with_config(system.config());
    let (_, installed) = alpm.scan().links().unwrap();
    let rivals = |other: &str| installed.0.contains(&name("gimp"), &name(other));

    assert!(rivals("gimp-devel"));
    assert!(rivals("gimp-next"));
    assert!(!rivals("gimp-late"));
    assert!(!rivals("gimp"));
}

#[test]
fn an_offered_package_names_what_it_needs_and_who_provides_it() {
    let system = System::new(&["extra"]);
    system.sync_full(
        "extra",
        &[
            (
                "figlet-fonts",
                "1-1",
                &block("DEPENDS", &["figlet>=2", "sh"]),
            ),
            ("bash", "5-1", &block("PROVIDES", &["sh"])),
        ],
    );
    system.install(&["bash"]);

    let alpm = Libalpm::with_config(system.config());
    let (offered, _) = alpm.scan().links().unwrap();

    assert_eq!(offered.needs[&name("figlet-fonts")], ["figlet", "sh"]);
    assert_eq!(offered.providers["sh"], [name("bash")]);
}

#[test]
fn without_a_synced_database_there_are_no_links() {
    let system = System::new(&["extra"]);
    system.install(&["bash"]);

    let alpm = Libalpm::with_config(system.config());

    assert_eq!(
        alpm.scan().links().map(|_links| ()),
        Err(ProbeError::Unavailable)
    );
}
