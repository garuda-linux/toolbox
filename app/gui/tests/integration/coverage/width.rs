//! No page is wider than its window, down to the smallest one.

use egui::Theme;
use toolbox_gui::Setup;
use toolbox_gui_kit::testing::sideways_handles;

use super::{WIDE, page, pages};
use crate::common::SMALLEST;

/// A window of 1024 × 768 pixels at a zoom of 150 %.
const ZOOMED: (f32, f32) = (683.0, 512.0);

#[test]
fn no_page_is_wider_than_its_window() {
    let mut wider = Vec::new();
    for language in ["en-US", "de-DE"] {
        for size in [SMALLEST, ZOOMED, WIDE] {
            for id in pages() {
                let setup = Setup {
                    system_language: language.parse().unwrap(),
                    ..Setup::default()
                };

                let harness = page(id, Theme::Dark, size, setup);
                if !sideways_handles(&harness).is_empty() {
                    wider.push((language, size, id));
                }
            }
        }
    }

    assert!(wider.is_empty(), "{wider:#?}");
}
