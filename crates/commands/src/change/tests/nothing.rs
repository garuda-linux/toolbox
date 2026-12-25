use std::path::PathBuf;

use toolbox_catalog::ToggleCatalog;
use toolbox_cli::Exit;
use toolbox_cli::args::UnitChange;
use toolbox_core::features::kernels::kernels_of;
use toolbox_core::features::maintenance::{Leftovers, Operation};
use toolbox_plan::{PackageName, Toggle, UnitScope};
use toolbox_state::Snapshot;
use toolbox_state::parts::{EnabledUnits, EnabledUserUnits, InstalledPackages};
use toolbox_state::services::ActiveState;

use super::super::{KernelChange, Refused, kernel, left_links, needless, service, toggle};
use super::{SWITCHES, found, shown, unit};
use crate::testing::kernel_system;

#[test]
fn a_switch_that_is_off_already_says_why_there_is_nothing_to_do() {
    let catalog = ToggleCatalog::parse(SWITCHES, "settings.toml").unwrap();
    let mut system = Snapshot::default();
    system.insert(InstalledPackages::default());
    system.insert(EnabledUnits::default());

    let refused = toggle(
        shown(&[&catalog]),
        "enable-ananicy-cpp",
        Toggle::Off,
        &system,
    )
    .unwrap_err();

    assert_eq!(refused.exit(), Exit::Success);
    assert_eq!(
        refused.message(),
        "Nothing to do: `enable-ananicy-cpp` is off already."
    );
}

#[test]
fn enabling_an_enabled_unit_says_it_starts_at_boot_already() {
    let mut system = Snapshot::default();
    system.insert(EnabledUnits([unit()].into()));

    let refused = service(
        UnitChange::Enable,
        UnitScope::System,
        &unit(),
        found(ActiveState::Active),
        &system,
    )
    .unwrap_err();

    assert_eq!(refused.exit(), Exit::Success);
    assert_eq!(
        refused.message(),
        "Nothing to do: sshd.service starts at boot already."
    );
}

#[test]
fn enabling_an_enabled_unit_of_an_account_says_it_starts_at_login_already() {
    let mut system = Snapshot::default();
    system.insert(EnabledUserUnits([unit()].into()));

    let refused = service(
        UnitChange::Enable,
        UnitScope::User,
        &unit(),
        found(ActiveState::Active),
        &system,
    )
    .unwrap_err();

    assert_eq!(
        refused.message(),
        "Nothing to do: sshd.service starts at login already."
    );
}

#[test]
fn installing_an_installed_kernel_says_it_is_installed_already() {
    let snapshot = kernel_system("0");
    let (kernels, _) = kernels_of(&snapshot).unwrap();
    let lts = PackageName::new("linux-lts").unwrap();

    let queued = kernel(&kernels, &lts, KernelChange::Install, &snapshot);
    let refused = queued.unwrap_err();

    assert_eq!(refused.exit(), Exit::Success);
    assert_eq!(
        refused.message(),
        "Nothing to do: linux-lts is installed already."
    );
}

#[test]
fn a_clean_up_the_system_gives_nothing_to_do_says_so() {
    let clean = Leftovers {
        orphans: Some(0),
        database_lock: Some(false),
    };

    let messages = [Operation::RemoveOrphans, Operation::RemoveDatabaseLock]
        .map(|operation| needless(operation, || clean).map(|refused| refused.message().to_owned()));

    assert_eq!(
        messages,
        [
            Some("Nothing to do: no package is an orphan.".to_owned()),
            Some("Nothing to do: pacman's database is not locked.".to_owned()),
        ]
    );
    assert!(needless(Operation::RemoveOrphans, Leftovers::default).is_none());
    assert!(needless(Operation::CleanPackageCache, || clean).is_none());
}

/// systemd lists no unit whose file is gone, so it reads as switched off.
#[test]
fn a_link_left_by_a_deleted_unit_file_is_named_in_place_of_nothing_to_do() {
    let link = "/home/ada/.config/systemd/user/default.target.wants/sshd.service";
    let nothing = Refused::nothing("sshd.service does not start at login");
    let left = |refused, links: &[PathBuf]| {
        let unit = unit();
        left_links(
            refused,
            UnitChange::Disable,
            (UnitScope::User, &unit),
            || links.to_vec(),
        )
    };

    let named = left(nothing.clone(), &[PathBuf::from(link)]);
    assert_eq!(named.exit(), Exit::PageRule);
    assert_eq!(
        named.message(),
        format!(
            "sshd.service has no unit file any more, but the link that started it at login is still there\nremove it with: rm '{link}'"
        )
    );

    assert_eq!(left(nothing.clone(), &[]), nothing);

    let masked = Refused::Rule("sshd.service is masked".to_owned());
    assert_eq!(left(masked.clone(), &[PathBuf::from(link)]), masked);
}
