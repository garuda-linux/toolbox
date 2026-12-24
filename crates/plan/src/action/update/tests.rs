use strum::VariantArray as _;

use super::RemoteAction;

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
