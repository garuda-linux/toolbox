//! The search and the sort of a page's toolbar row in the room its title
//! leaves.

use egui::accesskit::Role;
use egui_kittest::kittest::Queryable as _;

use super::super::super::{SEARCH_LEAST, SearchTexts, page_header, page_toolbar, search_field};
use super::super::page_layout;
use crate::testing::harness;
use crate::widgets::{ButtonKind, PillButton};

const SORT: f32 = 200.0;
const TEXTS: SearchTexts<'_> = SearchTexts {
    name: "Search",
    hint: "Search",
    clear: "Clear",
};

#[test]
fn a_search_too_narrow_beside_the_title_moves_to_its_own_row() {
    for width in [420.0, 450.0, 500.0, 550.0, 600.0] {
        let mut harness = harness(width, 300.0).build_ui_state(
            |ui, text: &mut String| {
                page_header(ui, "Users", "Accounts.", 0.0, |_| {});
                page_toolbar(
                    ui,
                    text,
                    |text, ui| {
                        let room = ui.available_width();
                        _ = search_field(ui, "users", text, TEXTS, room.max(SEARCH_LEAST));
                    },
                    |_, ui| {
                        _ = PillButton::new("Sort", ButtonKind::Soft)
                            .at_least(SORT)
                            .show(ui);
                    },
                );
            },
            String::new(),
        );

        harness.run();
        let field = harness
            .get_by_role_and_label(Role::TextInput, "Search")
            .rect();

        assert!(
            field.width() >= SEARCH_LEAST - 0.5,
            "{} px in a window of {width}",
            field.width()
        );
    }
}

/// Whether the search shows beside the title of a page `width` wide, with
/// `rows` in its body.
fn beside_the_title(width: f32, rows: u8) -> bool {
    let mut harness = harness(width, 300.0).build_ui_state(
        |root, text: &mut String| {
            page_layout(
                root,
                "users",
                text,
                |text, ui| {
                    page_header(ui, "Users", "Accounts.", 0.0, |_| {});
                    page_toolbar(
                        ui,
                        text,
                        |text, ui| _ = search_field(ui, "users", text, TEXTS, SEARCH_LEAST),
                        |_, ui| {
                            _ = PillButton::new("Sort", ButtonKind::Soft)
                                .at_least(SORT)
                                .show(ui);
                        },
                    );
                    true
                },
                |_, ui| {
                    for row in 0..rows {
                        ui.label(format!("Row {row}"));
                    }
                },
            );
        },
        String::new(),
    );

    harness.run();
    let title = harness.get_by_role_and_label(Role::Heading, "Users").rect();
    let field = harness
        .get_by_role_and_label(Role::TextInput, "Search")
        .rect();

    field.top() < title.bottom()
}

/// The tabs of one page share its header. A long list on one of them keeps
/// a scroll strip, which narrows the header.
#[test]
fn a_header_has_as_many_rows_over_a_long_body_as_over_a_short_one() {
    for width in (400_u16..600).step_by(10) {
        let width = f32::from(width);
        assert_eq!(
            beside_the_title(width, 0),
            beside_the_title(width, 60),
            "a page of {width}"
        );
    }
}
