use proptest::prelude::*;

use crate::{LoaderDefault, LoaderEntryId};

/// As `bootctl list` showed them on the Garuda Lima image, and the name
/// snapper-sdboot gives its entries.
#[test]
fn real_entry_ids_pass() {
    for id in [
        "garuda-7.3.1-1-garuda.efi",
        "garuda-7.3.1-1-garuda-fallback.efi",
        "auto-reboot-to-firmware-setup",
        "snapper-sdboot-7.conf",
    ] {
        assert_eq!(LoaderEntryId::new(id).unwrap().as_str(), id);
    }
}

/// An image's entry, the glob of `loader.conf(5)`'s example and `@saved`.
#[test]
fn a_default_takes_an_id_a_glob_or_saved() {
    for default in [
        "garuda-7.3.1-1-garuda.efi",
        "01234567890abcdef1234567890abdf0-*",
        "@saved",
    ] {
        assert_eq!(LoaderDefault::new(default).unwrap().as_str(), default);
    }
}

proptest! {
    /// `LoaderDefault::from` takes an entry id's value without a check.
    #[test]
    fn every_entry_id_is_a_default(
        value in r"[A-Za-z0-9._+~@-]{1,260}|[A-Za-z0-9._+~@*?\[\] -]{0,12}|\PC{0,8}",
    ) {
        if LoaderEntryId::new(&value).is_ok() {
            prop_assert!(LoaderDefault::new(&value).is_ok(), "{value:?}");
        }
    }
}
