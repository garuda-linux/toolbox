use std::collections::BTreeSet;

use strum::VariantArray as _;

use super::{PageLook as _, SEARCH_ICON};
use crate::page::PageId;

#[test]
fn pages_have_distinct_icons() {
    let icons: BTreeSet<_> = PageId::VARIANTS
        .iter()
        .map(|page| page.icon().name())
        .collect();

    assert_eq!(icons.len(), PageId::VARIANTS.len());
}

#[test]
fn the_search_entry_has_a_glyph_no_page_has() {
    for &page in PageId::VARIANTS {
        assert_ne!(
            page.icon(),
            SEARCH_ICON,
            "{page:?} looks like the Search entry"
        );
    }
}

#[test]
fn only_about_takes_the_information_glyph() {
    for &page in PageId::VARIANTS {
        if page != PageId::About {
            assert_ne!(
                page.icon(),
                toolbox_gui_kit::icons::HELP_ABOUT,
                "{page:?} looks like the About page's information glyph"
            );
        }

        assert_ne!(
            page.icon().name(),
            "documentinfo",
            "{page:?} uses the circled i of documentinfo"
        );
    }
}
