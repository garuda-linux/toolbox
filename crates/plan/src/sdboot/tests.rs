use super::{MAX_ENTRIES, SdBootMenu};
use crate::testing::sdboot::{GARUDA_7_3_1_1_GARUDA_EFI_HEAD, uki};

/// A menu past the limit, as a helper of another version could send one.
fn overfull() -> SdBootMenu {
    let entry = uki("garuda.efi", GARUDA_7_3_1_1_GARUDA_EFI_HEAD);

    SdBootMenu {
        entries: vec![entry; MAX_ENTRIES + 2],
        cut: 1,
        ..SdBootMenu::default()
    }
}

#[test]
fn any_decoded_menu_is_cut_to_the_limit() {
    let line = serde_json::to_string(&overfull()).unwrap();

    for menu in [
        SdBootMenu::parse(&line).unwrap(),
        serde_json::from_str::<SdBootMenu>(&line).unwrap(),
    ] {
        assert_eq!(menu.entries.len(), MAX_ENTRIES);
        assert_eq!(menu.cut, 3);
    }
}
