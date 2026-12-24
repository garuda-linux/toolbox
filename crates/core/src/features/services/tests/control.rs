use std::path::PathBuf;

use toolbox_plan::{Toggle, UnitOperation, UnitScope};
use toolbox_state::services::{ActiveState, FileState, Reload, UnitInfo, UnitMask};

use super::super::{ControlRefusal, UnitWish, control_refusal, file_blocks_mask, wish_refusal};
use super::info;

/// systemd answers a reload of such a unit with "Job type reload is not
/// applicable", after the step started.
#[test]
fn a_running_unit_without_reload_support_does_not_reload() {
    assert_eq!(
        control_refusal(
            UnitOperation::Reload,
            ActiveState::Active,
            UnitMask::Off,
            Reload::Unsupported
        ),
        Some(ControlRefusal::CannotReload)
    );
}

#[test]
fn a_unit_that_reloads_or_was_not_asked_may_reload() {
    for reload in [Reload::Supported, Reload::Unknown] {
        assert_eq!(
            control_refusal(
                UnitOperation::Reload,
                ActiveState::Active,
                UnitMask::Off,
                reload
            ),
            None,
            "{reload:?}"
        );
    }
}

/// Starting it is the answer for a stopped unit, whatever its support.
#[test]
fn a_stopped_unit_is_not_running_before_it_cannot_reload() {
    assert_eq!(
        control_refusal(
            UnitOperation::Reload,
            ActiveState::Inactive,
            UnitMask::Off,
            Reload::Unsupported
        ),
        Some(ControlRefusal::NotRunning)
    );
}

/// Only a reload asks for the support.
#[test]
fn a_restart_ignores_the_reload_support() {
    assert_eq!(
        control_refusal(
            UnitOperation::Restart,
            ActiveState::Active,
            UnitMask::Off,
            Reload::Unsupported
        ),
        None
    );
}

/// The page shows Masked in place of the At boot switch.
#[test]
fn a_masked_unit_keeps_its_at_boot_state() {
    for on in [Toggle::On, Toggle::Off] {
        assert_eq!(
            wish_refusal(UnitWish::AtBoot(on), UnitMask::Lasting, None, false),
            Some(ControlRefusal::MaskedAtBoot)
        );
        assert_eq!(
            wish_refusal(UnitWish::AtBoot(on), UnitMask::Off, None, false),
            None
        );
        assert_eq!(
            wish_refusal(UnitWish::Masked(on), UnitMask::Lasting, None, false),
            None
        );
    }
}

/// `systemctl unmask` leaves a mask in `/run`, so no unmask is offered. A
/// lasting mask goes beside it.
#[test]
fn a_mask_made_at_runtime_is_not_lifted() {
    let refusal = Some(ControlRefusal::MaskedAtRuntime);
    let runtime = UnitMask::Runtime;

    for wish in [
        UnitWish::AtBoot(Toggle::On),
        UnitWish::AtBoot(Toggle::Off),
        UnitWish::Masked(Toggle::Off),
    ] {
        assert_eq!(
            wish_refusal(wish, runtime, None, false),
            refusal,
            "{wish:?}"
        );
    }

    assert_eq!(
        wish_refusal(UnitWish::Masked(Toggle::On), runtime, None, false),
        None
    );
    assert_eq!(
        control_refusal(
            UnitOperation::Start,
            ActiveState::Inactive,
            runtime,
            Reload::Unknown
        ),
        refusal
    );
}

/// systemd answers `File … already exists` after the step started.
#[test]
fn a_unit_whose_own_file_lies_where_the_mask_goes_is_not_masked() {
    assert_eq!(
        wish_refusal(UnitWish::Masked(Toggle::On), UnitMask::Off, None, true),
        Some(ControlRefusal::OwnFile)
    );
    assert_eq!(
        wish_refusal(UnitWish::Masked(Toggle::On), UnitMask::Off, None, false),
        None
    );
    assert_eq!(
        wish_refusal(UnitWish::Masked(Toggle::Off), UnitMask::Lasting, None, true),
        None,
        "a masked unit's link lies there itself"
    );
}

#[test]
fn the_mask_folder_is_the_admins_or_the_users_own() {
    let unit = |path: &str| UnitInfo {
        file: Some(PathBuf::from(path)),
        ..info(
            "local.service",
            "",
            ActiveState::Inactive,
            FileState::Static,
        )
    };

    for (path, scope, blocks) in [
        ("/etc/systemd/system/local.service", UnitScope::System, true),
        (
            "/usr/lib/systemd/system/local.service",
            UnitScope::System,
            false,
        ),
        (
            "/run/systemd/system/local.service",
            UnitScope::System,
            false,
        ),
        (
            "/home/user/.config/systemd/user/local.service",
            UnitScope::User,
            true,
        ),
        (
            "/usr/lib/systemd/user/local.service",
            UnitScope::User,
            false,
        ),
        ("/etc/systemd/user/local.service", UnitScope::User, false),
    ] {
        assert_eq!(file_blocks_mask(&unit(path), scope), blocks, "{path}");
    }

    let without = info(
        "local.service",
        "",
        ActiveState::Inactive,
        FileState::Unknown,
    );

    assert!(!file_blocks_mask(&without, UnitScope::System));
}
