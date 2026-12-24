use super::shown;
use crate::RootAction;

#[test]
fn cleaning_the_cache_keeps_the_newest_version_of_installed_packages() {
    assert_eq!(
        shown(&RootAction::CleanPackageCache),
        [
            "paccache -ruk0",
            "paccache -rk1",
            "rm -r /var/cache/pacman/pkg/download-??????  # only while no package program uses them",
        ]
    );
}

#[test]
fn refreshing_the_keyring_has_a_fixed_command() {
    assert_eq!(
        shown(&RootAction::RefreshKeyring),
        ["pacman-key --refresh-keys"]
    );
}
