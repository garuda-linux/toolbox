//! A restored queue meets the page's guards once the file and the
//! Plymouth themes are known.

use toolbox_plan::sdboot::{LoaderSetting, LoaderTimeout};
use toolbox_plan::testing::grub::adds;
use toolbox_plan::{GrubKey, GrubSetting, GrubTimeout};
use toolbox_state::boot::BootLoader;
use toolbox_state::probes::FailedProbes;

use super::super::{recheck, recheck_grub};
use super::sdboot::{LIVE, image};
use super::{LIMA, system, with_plymouth};
use crate::domains::{
    GrubDefaults, KernelSetting, LoaderSettingsDomain, PlymouthThemes, SdBootKernelDomain,
};
use crate::test_support::{count, plymouth_theme};
use crate::{ChangeSet, Single, Snapshot};

const QUOTED: &str = "GRUB_CMDLINE_LINUX_DEFAULT='quiet acpi_osi=\"Windows 2015\"'\n";

fn probed(mut snapshot: Snapshot) -> Snapshot {
    snapshot.insert(FailedProbes::default());
    snapshot
}

fn restore_line(changes: &mut ChangeSet, words: &str) {
    GrubDefaults::want(
        changes,
        GrubSetting::KernelParameters(adds(words)),
        &Snapshot::default(),
    );
}

#[test]
fn a_restored_plymouth_theme_that_is_not_installed_is_dropped() {
    let snapshot = with_plymouth(system(LIMA, &["plymouth"]));
    let mut changes = ChangeSet::default();

    changes.want::<PlymouthThemes>(Single, plymouth_theme("no-such-theme"), &snapshot);

    assert_eq!(count(recheck(&mut changes, &snapshot)), Some(1));
    assert!(changes.is_empty());
}

#[test]
fn an_installed_restored_plymouth_theme_keeps_its_wish() {
    let snapshot = with_plymouth(system(LIMA, &["plymouth"]));
    let mut changes = ChangeSet::default();

    changes.want::<PlymouthThemes>(Single, plymouth_theme("spinner"), &snapshot);
    assert_eq!(count(recheck(&mut changes, &snapshot)), Some(0));
    assert_eq!(changes.len(), 1);
}

#[test]
fn a_restored_plymouth_theme_waits_for_the_theme_list() {
    let snapshot = system(LIMA, &["plymouth"]);
    let mut changes = ChangeSet::default();

    changes.want::<PlymouthThemes>(Single, plymouth_theme("no-such-theme"), &snapshot);

    assert_eq!(recheck(&mut changes, &snapshot), None);
    assert_eq!(changes.len(), 1);
}

/// The page leaves a command line it cannot write back word for word
/// alone, so a restored one would overwrite what it never showed.
#[test]
fn a_restored_command_line_over_a_custom_one_is_dropped() {
    let mut changes = ChangeSet::default();
    let timeout = GrubSetting::Timeout(GrubTimeout::new(9).unwrap());

    restore_line(&mut changes, "quiet splash");
    GrubDefaults::want(&mut changes, timeout.clone(), &Snapshot::default());

    assert_eq!(
        count(recheck_grub(&mut changes, &probed(system(QUOTED, &[])))),
        Some(1)
    );
    assert_eq!(
        GrubDefaults::queued(&changes, GrubKey::KernelParameters),
        None
    );
    assert_eq!(
        GrubDefaults::queued(&changes, GrubKey::Timeout),
        Some(timeout)
    );
}

#[test]
fn a_restored_command_line_over_a_plain_one_stays() {
    let mut changes = ChangeSet::default();

    restore_line(&mut changes, "quiet splash");

    assert_eq!(
        count(recheck_grub(&mut changes, &probed(system(LIMA, &[])))),
        Some(0)
    );
    assert_eq!(changes.len(), 1);
}

#[test]
fn a_restored_grub_setting_waits_for_the_file() {
    let mut changes = ChangeSet::default();

    restore_line(&mut changes, "quiet splash");

    assert_eq!(recheck_grub(&mut changes, &Snapshot::default()), None);
    assert_eq!(changes.len(), 1);
}

/// Each loader's own settings are checked, those of the other have nothing
/// to change.
#[test]
fn restored_settings_of_the_other_boot_loader_are_dropped() {
    let mut on_grub = probed(system(LIMA, &[]));
    on_grub.insert(BootLoader::Grub);
    let on_sdboot = probed(image(LIVE, &[]));

    for (snapshot, left) in [
        (on_grub, ["grub-settings"].as_slice()),
        (on_sdboot, &["loader-settings", "sdboot-kernel"]),
    ] {
        let mut changes = ChangeSet::default();
        GrubDefaults::want(
            &mut changes,
            GrubSetting::Timeout(GrubTimeout::new(9).unwrap()),
            &Snapshot::default(),
        );
        SdBootKernelDomain::want(
            &mut changes,
            KernelSetting::PlymouthTheme(plymouth_theme("spinner")),
            &Snapshot::default(),
        );
        LoaderSettingsDomain::want(
            &mut changes,
            LoaderSetting::Timeout(Some(LoaderTimeout::Seconds(9))),
            &Snapshot::default(),
        );

        let dropped = recheck_grub(&mut changes, &snapshot);

        assert_eq!(count(dropped), Some(3 - left.len()));
        assert_eq!(changes.len(), left.len());
        assert!(left.iter().all(|id| changes.holds(id)), "{changes:?}");
    }
}
