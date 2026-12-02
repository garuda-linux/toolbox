use strum::VariantArray as _;

use super::RemoteAction;

#[test]
fn every_remote_action_has_its_own_id() {
    let mut ids: Vec<&str> = RemoteAction::VARIANTS
        .iter()
        .map(RemoteAction::into_str)
        .collect();

    ids.sort_unstable();
    ids.dedup();

    assert_eq!(ids.len(), RemoteAction::VARIANTS.len());
}

#[test]
fn the_ids_are_garuda_updates_arguments() {
    let ids: Vec<&str> = RemoteAction::VARIANTS
        .iter()
        .map(RemoteAction::into_str)
        .collect();

    assert_eq!(
        ids,
        [
            "fix",
            "keyring",
            "fullfix",
            "reset-audio",
            "reset-snapper",
            "reinstall"
        ]
    );
}
