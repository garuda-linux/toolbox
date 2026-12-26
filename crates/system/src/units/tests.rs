use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use toolbox_plan::UnitName;

use super::{
    FailedUnitSource as _, Systemctl, UnitSource as _, list_args, parse_failed, parse_listed,
};
use crate::ProbeError;
use crate::test_support::fake_program;

/// The listings of the Lima VM, each from the argv of [`list_args`] with one
/// `--state` added, or from `list-units --state=failed`.
const LISTED_ENABLED: &str = include_str!("fixtures/enabled");
const LISTED_ENABLED_RUNTIME: &str = include_str!("fixtures/enabled-runtime");
const LISTED_MASKED: &str = include_str!("fixtures/masked");
const LISTED_USER_ENABLED: &str = include_str!("fixtures/user-enabled");
const LISTED_USER_MASKED: &str = include_str!("fixtures/user-masked");
const LISTED_FAILED: &str = include_str!("fixtures/failed");
/// The whole list of an installed Garuda, from the argv of [`list_args`].
const INSTALLED: &str = include_str!("fixtures/installed/system");
const INSTALLED_USER: &str = include_str!("fixtures/installed/user");
const IS_ENABLED: &str = include_str!("fixtures/installed/is-enabled-instances.txt");

fn units(names: &[&str]) -> BTreeSet<UnitName> {
    names
        .iter()
        .map(|name| UnitName::new(*name).unwrap())
        .collect()
}

fn user_enabled() -> BTreeSet<UnitName> {
    units(&[
        "dbus-broker.service",
        "p11-kit-server.service",
        "systemd-tmpfiles-setup.service",
        "gssuserproxy.socket",
        "p11-kit-server.socket",
        "ssh-agent.socket",
        "systemd-storage-fs.socket",
        "machines.target",
        "systemd-tmpfiles-clean.timer",
    ])
}

#[test]
fn the_first_column_names_the_unit() {
    let listed = parse_listed(LISTED_ENABLED);

    assert_eq!(listed.enabled.len(), 51);
    assert!(listed.enabled.is_superset(&units(&[
        "getty@.service",
        "sshd.service",
        "systemd-userdbd.socket",
        "remote-fs.target",
    ])));
    assert_eq!(parse_listed(LISTED_USER_ENABLED).enabled, user_enabled());
}

/// The Lima `enabled-runtime` listing and made-up broken lines in front of
/// the user listing.
#[test]
fn odd_lines_are_skipped() {
    let output = format!(
        "\n{LISTED_ENABLED_RUNTIME}\
         not a unit\n\
         -bad.service enabled enabled\n\
         noextension enabled enabled\n\
         lonely.service\n\
         3 unit files listed.\n\
         {LISTED_USER_ENABLED}"
    );

    assert_eq!(parse_listed(&output).enabled, user_enabled());
}

#[test]
fn one_listing_answers_every_state() {
    let system = parse_listed(INSTALLED);

    assert_eq!(system.enabled.len(), 25);
    assert_eq!(system.masked, units(&["wpa_supplicant.service"]));

    let user = parse_listed(INSTALLED_USER);

    assert_eq!(user.enabled.len(), 6);
    assert!(user.masked.is_empty());
    assert_eq!(user.listed.len(), INSTALLED_USER.lines().count());
}

/// A disabled, static, alias, generated, masked or template unit has a file
/// too. Only `-.mount` is no name a change can hold.
#[test]
fn every_unit_with_a_file_is_listed() {
    let listed = parse_listed(INSTALLED).listed;

    assert_eq!(listed.len(), INSTALLED.lines().count() - 1);
    assert!(listed.is_superset(&units(&[
        "xfs_scrub_all.timer",
        "systemd-tmpfiles-clean.timer",
        "capsule@.service",
        "dbus.service",
        "home.mount",
        "wpa_supplicant.service",
    ])));
}

#[test]
fn a_mask_of_this_boot_is_listed_apart() {
    let states = parse_listed(INSTALLED);
    let initrd = units(&["NetworkManager-initrd.service"]);

    assert!(states.limits.at_runtime.is_superset(&initrd));
    assert!(states.masked.is_disjoint(&initrd));
}

#[test]
fn another_name_of_a_unit_is_listed_as_an_alias() {
    let aliases = parse_listed(INSTALLED).limits.aliases;

    assert!(aliases.is_superset(&units(&[
        "dbus-org.freedesktop.login1.service",
        "autovt@.service",
        "default.target",
    ])));
    assert!(aliases.is_disjoint(&units(&["systemd-logind.service", "getty@.service"])));
}

#[test]
fn a_missing_program_is_unavailable() {
    let systemctl = Systemctl::with_program("toolbox-system-no-such-program");

    assert_eq!(systemctl.system_unit_files(), Err(ProbeError::Unavailable));
    assert_eq!(systemctl.user_unit_files(), Err(ProbeError::Unavailable));
}

#[test]
fn a_failing_program_is_a_failure() {
    let (_folder, program) = fake_program("", "Failed to connect to bus", 1);
    let systemctl = Systemctl::with_program(program);

    assert!(matches!(
        systemctl.system_unit_files(),
        Err(error) if error.is_failure()
    ));
    assert!(matches!(
        systemctl.user_unit_files(),
        Err(error) if error.is_failure()
    ));
}

/// A sandbox without a system or user manager may still fail, but only a
/// missing systemctl is "not available". The adapter never reads `PATH`,
/// so a systemctl found only there counts as missing.
#[test]
fn real_systemctl_answers_or_is_unavailable() {
    let systemctl = Systemctl::new();
    let installed = Path::new(&systemctl.program).is_file();
    let system = systemctl.system_unit_files();
    let user = systemctl.user_unit_files();

    if installed {
        assert_ne!(system, Err(ProbeError::Unavailable));
        assert_ne!(user, Err(ProbeError::Unavailable));
    } else {
        assert_eq!(system, Err(ProbeError::Unavailable));
        assert_eq!(user, Err(ProbeError::Unavailable));
    }
}

/// No `masked-runtime` unit was captured. The Lima `enabled-runtime`
/// listing stands in with its state renamed.
#[test]
fn masked_units_are_read_the_same_way() {
    let output = format!(
        "{LISTED_MASKED}{}{LISTED_ENABLED}",
        LISTED_ENABLED_RUNTIME.replace("enabled-runtime", "masked-runtime ")
    );

    assert_eq!(
        parse_listed(&output).masked,
        units(&[
            "systemd-firstboot.service",
            "toolbox-fixture-masked.service"
        ])
    );
    assert_eq!(
        parse_listed(LISTED_USER_MASKED).masked,
        units(&["toolbox-fixture-user.service"])
    );
}

#[test]
fn a_fake_systemctl_gives_every_state_per_scope() {
    let (_folder, program) = fake_program(LISTED_USER_MASKED, "", 0);
    let systemctl = Systemctl::with_program(program);

    let system = systemctl.system_unit_files().unwrap();
    assert_eq!(system.masked.0, units(&["toolbox-fixture-user.service"]));
    assert!(system.enabled.0.is_empty());

    let user = systemctl.user_unit_files().unwrap();
    assert_eq!(user.masked.0, units(&["toolbox-fixture-user.service"]));
}

#[test]
fn the_listing_asks_systemctl_once_per_scope() {
    assert_eq!(
        list_args(&[]),
        ["list-unit-files", "--no-legend", "--no-pager", "--plain"]
    );
    assert_eq!(
        list_args(&["--user"]),
        [
            "--user",
            "list-unit-files",
            "--no-legend",
            "--no-pager",
            "--plain"
        ]
    );
}

/// The Lima listing with a made-up blank line and summary appended.
#[test]
fn a_failed_unit_is_named_by_its_first_column() {
    let output = format!("{LISTED_FAILED}\n2 loaded units listed.\n");

    assert_eq!(
        parse_failed(&output),
        units(&["cloud-init-main.service", "toolbox-fixture-failed.service"])
    );
}

#[test]
fn the_failed_units_come_from_systemctl() {
    let (_folder, program) = fake_program(LISTED_FAILED, "", 0);

    assert_eq!(
        Systemctl::with_program(program).failed_units(),
        Ok(vec![
            UnitName::new("cloud-init-main.service").unwrap(),
            UnitName::new("toolbox-fixture-failed.service").unwrap(),
        ])
    );
}

/// Where systemd runs, a missing systemctl hides failed services. Without
/// systemd there are none to hide.
#[test]
fn a_missing_systemctl_is_a_failure_only_where_systemd_runs() {
    let booted = tempfile::tempdir().unwrap();
    let missing = Systemctl::with_program("toolbox-system-no-such-program");
    let beside = |path: PathBuf| Systemctl {
        booted: path,
        ..missing.clone()
    };

    let failed = beside(booted.path().to_path_buf()).failed_units();
    let elsewhere = beside(booted.path().join("none")).failed_units();

    assert!(
        matches!(&failed, Err(error) if error.is_failure()),
        "{failed:?}"
    );
    assert_eq!(elsewhere, Err(ProbeError::Unavailable));
}

/// systemctl prints nothing and exits 1 when it lists no unit (systemd 261.3
/// with `--state=masked-runtime`), which is an empty listing and not a
/// failure.
#[test]
fn a_listing_without_a_unit_is_empty() {
    let (_folder, program) = fake_program("", "", 1);
    let systemctl = Systemctl::with_program(program);

    let system = systemctl.system_unit_files().unwrap();
    assert!(system.enabled.0.is_empty());
    assert!(system.masked.0.is_empty());
}

/// The user scope without its bus exits 1 and says why on stderr.
#[test]
fn a_failure_that_names_its_reason_stays_one() {
    let (_folder, program) = fake_program("", "Failed to connect to user scope bus", 1);

    assert!(matches!(
        Systemctl::with_program(program).user_unit_files(),
        Err(error) if error.is_failure()
    ));
}

/// `systemctl is-enabled` of an installed Garuda beside its listing, which
/// names the template alone.
#[test]
fn an_enabled_instance_counts_beside_its_template() {
    let asked = ["getty@tty1.service", "getty@tty2.service", "getty@.service"];
    let says = |place: usize| IS_ENABLED.lines().nth(place + 2);
    let states = parse_listed(INSTALLED);
    assert!(!states.enabled.contains(&UnitName::new(asked[0]).unwrap()));

    let states = states.with_instances(units(&["getty@tty1.service", "nothere@x.service"]));

    for (place, name) in asked.into_iter().enumerate() {
        let enabled = states.enabled.contains(&UnitName::new(name).unwrap());
        assert_eq!(enabled, says(place) == Some("enabled"), "{name}");
    }

    assert_eq!(says(3), Some("not-found"));
    assert!(
        !states
            .enabled
            .contains(&UnitName::new("nothere@x.service").unwrap())
    );
}

/// The installed listing with the template masked.
#[test]
fn an_instance_of_a_masked_template_never_starts() {
    let listing = INSTALLED.replace(
        "getty@.service                               enabled ",
        "getty@.service                               masked  ",
    );

    let instance = units(&["getty@tty1.service"]);

    let states = parse_listed(&listing).with_instances(instance.clone());

    assert!(
        states
            .masked
            .contains(&UnitName::new("getty@.service").unwrap())
    );
    assert!(states.enabled.is_disjoint(&instance));
}
