//! The codes the UI compares, pinned: they are derived from the variant
//! names, so a renamed variant would change one without a word.

mod part_missing;
mod recheck;

use super::{boot, bootrepair, kernels, locales, network, users};
use crate::features::RefusalText as _;

#[test]
fn the_codes_of_locales_refusal_stay() {
    for (value, code) in [
        (locales::Refusal::SystemLocale, "system-locale"),
        (locales::Refusal::LastLocale, "last-locale"),
        (locales::Refusal::NotEnabled, "not-enabled"),
        (locales::Refusal::SystemUnread, "system-unread"),
        (locales::Refusal::PackNotListed, "pack-not-listed"),
    ] {
        assert_eq!(value.code(), code);
    }
}

#[test]
fn the_codes_of_kernels_refusal_stay() {
    for (value, code) in [
        (kernels::Refusal::Running, "running"),
        (kernels::Refusal::RunningUnknown, "running-unknown"),
        (kernels::Refusal::LastKernel, "last-kernel"),
        (kernels::Refusal::DefaultQueued, "default-queued"),
    ] {
        assert_eq!(value.code(), code);
    }
}

#[test]
fn the_codes_of_bootrepair_refusal_stay() {
    for (value, code) in [
        (bootrepair::Refusal::NotOffered, "not-offered"),
        (bootrepair::Refusal::Unavailable, "unavailable"),
        (bootrepair::Refusal::UnknownSystem, "unknown-system"),
        (bootrepair::Refusal::InUse, "in-use"),
        (bootrepair::Refusal::UnknownTarget, "unknown-target"),
        (bootrepair::Refusal::NoPassphrase, "empty"),
    ] {
        assert_eq!(value.code(), code);
    }
}

#[test]
fn the_codes_of_boot_refusal_stay() {
    for (value, code) in [
        (boot::Refusal::Unavailable, "unavailable"),
        (boot::Refusal::CustomCommandLine, "custom-command-line"),
        (boot::Refusal::TooManyParameters, "too-many-parameters"),
        (boot::Refusal::UnknownTheme, "unknown-theme"),
        (boot::Refusal::Remembers, "remembers"),
        (boot::Refusal::KernelLeaving, "kernel-leaving"),
    ] {
        assert_eq!(value.code(), code);
    }
}

#[test]
fn the_codes_of_users_refusal_stay() {
    for (value, code) in [
        (users::Refusal::Unavailable, "unavailable"),
        (users::Refusal::UnknownUser, "unknown-user"),
        (users::Refusal::UnknownGroup, "unknown-group"),
        (users::Refusal::Root, "root"),
        (users::Refusal::CurrentUser, "current-user"),
        (users::Refusal::CurrentUserHome, "current-user-home"),
        (users::Refusal::OwnAccountUnknown, "own-account-unknown"),
        (users::Refusal::SystemAccount, "system-account"),
        (users::Refusal::LastAdmin, "last-admin"),
        (users::Refusal::LastAdminLock, "last-admin-lock"),
        (users::Refusal::LockStateUnknown, "lock-state-unknown"),
        (users::Refusal::PrimaryGroup, "primary-group"),
        (users::Refusal::SystemGroup, "system-group"),
        (users::Refusal::UserExists, "user-exists"),
        (users::Refusal::GroupExists, "group-exists"),
        (users::Refusal::ShellNotListed, "shell-not-listed"),
        (users::Refusal::ShellsUnread, "shells-unread"),
        (users::Refusal::UidInUse, "uid-in-use"),
        (users::Refusal::UidOutOfRange, "uid-out-of-range"),
        (users::Refusal::HomeTaken, "home-taken"),
        (users::Refusal::HomeInsideAnother, "home-inside-another"),
        (users::Refusal::HomeAroundAnother, "home-around-another"),
        (users::Refusal::HomeOverlapsOwn, "home-overlaps-own"),
        (users::Refusal::HomeNotDeletable, "home-not-deletable"),
        (users::Refusal::HomeHoldsAnother, "home-holds-another"),
        (users::Refusal::UserLeaving, "user-leaving"),
        (users::Refusal::GroupLeaving, "group-leaving"),
    ] {
        assert_eq!(value.code(), code);
    }
}

#[test]
fn the_codes_of_network_refusal_stay() {
    assert_eq!(network::Refusal::OtherFile.code(), "other-file");
    assert_eq!(network::Refusal::Unavailable.code(), "unavailable");
}

#[test]
fn a_missing_passphrase_has_the_code_of_an_empty_password() {
    assert_eq!(
        bootrepair::Refusal::NoPassphrase.code(),
        toolbox_plan::InvalidPasswordError::Empty.into_str()
    );
}
