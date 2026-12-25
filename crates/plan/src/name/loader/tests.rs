use proptest::prelude::*;

use crate::{KernelRelease, LoaderDefault, LoaderEntryId};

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

#[test]
fn a_default_goes_with_the_kernel_whose_release_it_holds() {
    let goes = |default: &str, release: &str| {
        LoaderDefault::new(default)
            .unwrap()
            .goes_with(&KernelRelease::new(release).unwrap())
    };

    assert!(goes("garuda-*-garuda.efi", "7.3.1-1-garuda"));
    assert!(goes("garuda-*-garuda-fallback.efi", "7.3.1-1-garuda"));
    assert!(goes("garuda-7.3.1-arch1-1.efi", "7.3.1-arch1-1"));
    assert!(goes("ab12-6.18.60-1-lts.conf", "6.18.60-1-lts"));

    assert!(!goes("garuda-*-garuda.efi", "6.18.60-1-lts"));
    assert!(!goes("garuda-17.3.1-arch1-1.efi", "7.3.1-arch1-1"));
    assert!(!goes("@saved", "7.3.1-1-garuda"));
    assert!(!goes("auto-windows", "7.3.1-1-garuda"));
}
