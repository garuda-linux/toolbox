//! A tiling desktop may make the window narrower than the app asks for.

use std::sync::Arc;

use egui::{Key, Vec2, vec2};
use egui_kittest::kittest::Queryable as _;
use toolbox_gui_kit::Loadable;
use toolbox_gui_kit::testing::{painted_text, sideways_handles};
use toolbox_plan::PackageName;
use toolbox_system::testing::status::quiet;
use toolbox_system::{PendingUpdate, Status};

use super::{Shown, greeted, news, page, post};
use crate::testing::PageFixture;

const SUMMARY: &str = "Ein Punkt sollte geprüft werden · letztes Update vor 16 Tagen";

fn greeted_in_german(size: Vec2) -> Shown {
    let mut harness = greeted();
    crate::i18n::set_language(&harness.ctx, &"de-DE".parse().unwrap());
    harness.set_size(size);
    harness.run();
    harness
}

#[test]
fn the_german_summary_wraps_instead_of_widening_the_page() {
    let harness = greeted_in_german(vec2(420.0, 800.0));

    let summary = painted_text(&harness, SUMMARY).unwrap();
    assert_eq!(summary.galley.rows.len(), 2);
    assert_eq!(sideways_handles(&harness), []);
}

#[test]
fn a_long_news_title_goes_below_its_day_instead_of_breaking_its_words() {
    let title = "Toolbox brings a new kernel series";
    let mut harness = page(PageFixture {
        news: Some(news(vec![post(title, None)])),
        ..PageFixture::default()
    });

    harness.set_size(vec2(400.0, 800.0));
    harness.run();

    let shown = painted_text(&harness, title).unwrap();
    assert_eq!(shown.galley.rows.len(), 1);
    assert_eq!(sideways_handles(&harness), []);
}

/// The page beside the collapsed sidebar of a window 360 px wide.
#[test]
fn a_long_tile_name_is_cut_instead_of_widening_the_page() {
    let harness = greeted_in_german(vec2(304.0, 1400.0));

    let widest = harness
        .get_by_label_contains("Letztes Update: ")
        .rect()
        .right();

    let right = harness.get_by_label_contains("Speicher: ").rect().right();

    assert_eq!(widest, right);
    assert_eq!(sideways_handles(&harness), []);
}

fn update_waits() -> PageFixture {
    let update = PendingUpdate {
        name: PackageName::new("linux-zen").unwrap(),
        from: toolbox_text::plain("7.1"),
        to: toolbox_text::plain("7.2"),
    };

    PageFixture {
        status: Some(Loadable::Loaded(Arc::new(Status {
            updates: Ok(vec![update]),
            ..quiet()
        }))),
        ..PageFixture::default()
    }
}

/// Beside the collapsed sidebar at 360 px, and beside the wide one at 480
/// and 540 px.
#[test]
fn the_update_row_keeps_its_links_and_button_inside_the_page() {
    for width in [304.0, 292.0, 232.0] {
        let mut harness = page(update_waits());
        crate::i18n::set_language(&harness.ctx, &"de-DE".parse().unwrap());
        harness.set_size(vec2(width, 1400.0));
        harness.run();

        let card = harness.get_by_label_contains("Speicher: ").rect().right();
        for name in ["Update vormerken", "Pakete anzeigen", "Jetzt aktualisieren"] {
            let right = harness.get_by_label(name).rect().right();
            assert!(
                right <= card,
                "{name} ends at {right} past {card} at {width}"
            );
        }
    }
}

#[test]
fn the_page_keys_scroll_the_updates_that_wait() {
    let updates = (100_u8..200).map(|number| PendingUpdate {
        name: PackageName::new(format!("package{number}")).unwrap(),
        from: toolbox_text::plain("7.1"),
        to: toolbox_text::plain("7.2"),
    });

    let mut harness = page(PageFixture {
        status: Some(Loadable::Loaded(Arc::new(Status {
            updates: Ok(updates.collect()),
            ..quiet()
        }))),
        ..PageFixture::default()
    });

    harness.get_by_label("Show Packages").click();
    harness.run();

    for (key, name) in [(Key::End, "package199"), (Key::Home, "package100")] {
        harness.key_press(key);
        harness.run();
        let row = harness.get_by_label(name).rect();
        assert!(harness.ctx.content_rect().contains_rect(row), "{row:?}");
    }
}
