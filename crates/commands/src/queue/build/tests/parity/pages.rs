//! What the Kernels and the Locales page queue through another page's
//! domain.

use toolbox_core::ChangeSet;
use toolbox_core::features::boot::edit::{Edit, edit};
use toolbox_plan::sdboot::{LoaderSettings, SdBootMenu};
use toolbox_plan::testing::grub::LIMA_GRUB_CFG;
use toolbox_plan::testing::sdboot::{GARUDA_7_3_1_1_GARUDA_EFI_HEAD, LOADER_CONF, uki};
use toolbox_plan::{GrubMenu, GrubPlatform, KernelRelease, PackageName};
use toolbox_state::Snapshot;
use toolbox_state::kernels::RunningKernel;
use toolbox_state::packages::PackageGraph;
use toolbox_state::parts::{InstalledPackages, SyncPackages};
use toolbox_state::probes::FailedProbes;

use super::super::Copy;
use super::{catalogs, system};
use crate::change::Refused;
use crate::queue::build::{Sources, build};
use crate::queue::queueable;
use crate::testing::{FakeSystem, command};

fn add(words: &[&str], snapshot: &Snapshot, changes: &mut ChangeSet) -> Result<(), Refused> {
    let live = FakeSystem {
        grub: Some(GrubMenu::for_platform(LIMA_GRUB_CFG, GrubPlatform::Efi)),
        ..system::reads()
    };

    add_on(&live, words, snapshot, changes)
}

pub(super) fn add_on(
    live: &FakeSystem,
    words: &[&str],
    snapshot: &Snapshot,
    changes: &mut ChangeSet,
) -> Result<(), Refused> {
    let sources = Sources {
        catalogs: &catalogs(),
        system: live,
        aur: &Copy::default(),
    };

    build(
        &queueable(&command(words)).unwrap(),
        &sources,
        snapshot,
        changes,
    )
}

fn uki_menu(conf: &str) -> FakeSystem {
    uki_named("garuda-7.3.1-1-garuda.efi", conf)
}

pub(super) fn uki_named(file: &str, conf: &str) -> FakeSystem {
    FakeSystem {
        menu: Some(SdBootMenu {
            settings: LoaderSettings::parse(conf),
            entries: vec![uki(file, GARUDA_7_3_1_1_GARUDA_EFI_HEAD)],
            ..SdBootMenu::default()
        }),
        ..FakeSystem::default()
    }
}

#[test]
fn the_default_kernel_joins_the_queue_as_its_boot_entry() {
    let snapshot = system::grub_install();
    let menu = GrubMenu::for_platform(LIMA_GRUB_CFG, GrubPlatform::Efi);
    let lts = PackageName::new("linux-lts").unwrap();
    let entry = menu.kernel_entry(&lts).unwrap().id.as_str().to_owned();
    let mut picked = ChangeSet::default();
    edit(Edit::Default(entry), &mut picked, &snapshot).unwrap();

    let mut changes = ChangeSet::default();
    add(
        &["kernels", "default", "linux-lts"],
        &snapshot,
        &mut changes,
    )
    .unwrap();

    assert_eq!(changes.to_saved().changes, picked.to_saved().changes);
}

/// The Boot page offers no entry whose kernel is queued to go.
#[test]
fn a_kernel_that_is_queued_to_go_becomes_no_default() {
    let mut snapshot = system::grub_install();
    let release = KernelRelease::new("7.3.1-1-garuda").unwrap();
    let package = Some(PackageName::new("linux-garuda").unwrap());
    snapshot.insert(RunningKernel { release, package });
    snapshot.insert(PackageGraph::default());
    let mut changes = ChangeSet::default();
    add(&["kernels", "remove", "linux-lts"], &snapshot, &mut changes).unwrap();

    let refused = add(
        &["kernels", "default", "linux-lts"],
        &snapshot,
        &mut changes,
    )
    .unwrap_err();

    assert!(matches!(refused, Refused::Rule(_)), "{refused:?}");
}

/// The page lists the packs of the locales as they will be, so the pack of
/// a locale that waits in the queue can be added beside it.
#[test]
fn a_pack_of_a_locale_that_is_queued_joins_the_queue_and_goes_again() {
    let mut snapshot = system::grub_install();
    let packages = |names: [&str; 2]| names.map(|name| PackageName::new(name).unwrap()).into();
    snapshot.insert(InstalledPackages(packages(["pacman", "thunderbird"])));
    snapshot.insert(SyncPackages(packages([
        "thunderbird",
        "thunderbird-i18n-de",
    ])));
    let install = ["locales", "packs", "install", "thunderbird-i18n-de"];
    let mut changes = ChangeSet::default();

    let refused = add(&install, &snapshot, &mut changes).unwrap_err();
    assert!(matches!(refused, Refused::Unknown(_)), "{refused:?}");

    add(
        &["locales", "enable", "de_DE.UTF-8"],
        &snapshot,
        &mut changes,
    )
    .unwrap();
    add(&install, &snapshot, &mut changes).unwrap();
    assert!(changes.holds("packages"));

    let remove = ["locales", "packs", "remove", "thunderbird-i18n-de"];
    add(&remove, &snapshot, &mut changes).unwrap();
    assert!(!changes.holds("packages"), "{:?}", changes.views());
}

/// systemd-boot names the unified image of the kernel in `loader.conf`.
#[test]
fn the_default_kernel_of_systemd_boot_joins_the_queue_as_its_image() {
    let snapshot = system::sdboot_install();
    let words = ["kernels", "default", "linux-garuda"];

    let mut changes = ChangeSet::default();
    add_on(&uki_menu(LOADER_CONF), &words, &snapshot, &mut changes).unwrap();
    assert!(changes.holds("loader-settings"), "{:?}", changes.views());

    let remembers = uki_menu(&format!("{LOADER_CONF}default @saved\n"));
    let mut untouched = ChangeSet::default();
    let refused = add_on(&remembers, &words, &snapshot, &mut untouched).unwrap_err();

    assert!(matches!(refused, Refused::Rule(_)), "{refused:?}");
    assert!(untouched.is_empty(), "{:?}", untouched.views());
}

/// `linux-garuda` may go.
pub(super) fn lts_runs() -> Snapshot {
    let mut snapshot = system::sdboot_install();
    let release = KernelRelease::new("6.18.60-1-lts").unwrap();
    let package = Some(PackageName::new("linux-lts").unwrap());
    snapshot.insert(RunningKernel { release, package });
    snapshot.insert(PackageGraph::default());
    snapshot.insert(FailedProbes::default());
    snapshot
}

/// GRUB refuses the same, whichever of the two is queued first.
#[test]
fn systemd_boot_takes_no_default_kernel_that_is_queued_to_go() {
    let snapshot = lts_runs();
    let live = uki_menu(LOADER_CONF);

    let remove = ["kernels", "remove", "linux-garuda"].as_slice();
    let by_kernel = &["kernels", "default", "linux-garuda"];
    let by_entry = &["boot", "set", "default", "garuda-7.3.1-1-garuda.efi"];

    for (first, second) in [
        (remove, by_kernel.as_slice()),
        (remove, by_entry),
        (by_kernel, remove),
        (by_entry, remove),
    ] {
        let mut changes = ChangeSet::default();
        add_on(&live, first, &snapshot, &mut changes).unwrap();
        let refused = add_on(&live, second, &snapshot, &mut changes).unwrap_err();

        assert!(
            matches!(refused, Refused::Rule(_)),
            "{second:?}: {refused:?}"
        );
    }
}
