use proptest::prelude::*;

use super::{KnownBootloaderId, KnownPackage, is_bootloader_id, is_package_name};
use crate::name::disk::MAX_BOOTLOADER_ID_CHARS;
use crate::name::rules::MAX_PACKAGE_CHARS;
use crate::{BootloaderId, PackageName};

const MELD: KnownPackage = KnownPackage::new("meld");
const GARUDA: KnownBootloaderId = KnownBootloaderId::new("Garuda");

#[test]
fn a_known_package_becomes_the_same_package_name() {
    assert_eq!(MELD.name(), PackageName::new("meld").unwrap());
}

#[test]
fn the_compile_time_check_refuses_what_the_rule_refuses() {
    let too_long = "a".repeat(MAX_PACKAGE_CHARS + 1);

    for value in ["", "-rf", ".hidden", "a b", "a;b", "ä", too_long.as_str()] {
        assert!(!is_package_name(value), "{value:?}");
        assert!(PackageName::new(value).is_err(), "{value:?}");
    }
}

proptest! {
    #[test]
    fn the_compile_time_check_agrees_with_the_rule(value in "\\PC{0,8}|[@_+a-z0-9.-]{0,12}") {
        prop_assert_eq!(is_package_name(&value), PackageName::new(&value).is_ok());
    }
}

#[test]
fn a_known_boot_loader_id_becomes_the_same_id() {
    assert_eq!(GARUDA.id(), BootloaderId::new("Garuda").unwrap());
}

#[test]
fn the_compile_time_id_check_refuses_what_the_rule_refuses() {
    let too_long = "a".repeat(MAX_BOOTLOADER_ID_CHARS + 1);

    for value in ["", "-rf", "_a", "a b", "a.b", "a/b", "ä", too_long.as_str()] {
        assert!(!is_bootloader_id(value), "{value:?}");
        assert!(BootloaderId::new(value).is_err(), "{value:?}");
    }
}

proptest! {
    #[test]
    fn the_compile_time_id_check_agrees_with_the_rule(value in "\\PC{0,8}|[_a-zA-Z0-9.-]{0,40}") {
        prop_assert_eq!(is_bootloader_id(&value), BootloaderId::new(&value).is_ok());
    }
}
