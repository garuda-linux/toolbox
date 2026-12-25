use egui::accesskit::Role;
use egui::{CursorIcon, Key, Margin, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

use super::super::{ClickSurface, SurfaceLook};
use crate::testing::{click_at, filled_rect, harness, lines_in, rims_in};
use crate::theme::CARD_RADIUS;
use crate::tokens;

const TILE: SurfaceLook = SurfaceLook::Tile {
    width: 200.0,
    padding: Margin::same(10),
};

/// Counts the clicks.
fn shown(look: SurfaceLook) -> Harness<'static, u8> {
    let mut harness = harness(300.0, 200.0).build_ui_state(
        move |ui, clicks: &mut u8| {
            let surface = ClickSurface {
                name: "Kernels",
                role: Role::Link,
                cursor: CursorIcon::PointingHand,
                look,
            };

            let response = surface.show(ui, |ui| {
                ui.allocate_space(vec2(120.0, 40.0));
            });

            *clicks += u8::from(response.clicked());
        },
        0,
    );

    harness.run();
    harness
}

fn has_bottom_line(harness: &Harness<'_, u8>, colour: egui::Color32) -> bool {
    let surface = harness.get_by_role_and_label(Role::Link, "Kernels").rect();
    let inset = f32::from(CARD_RADIUS);
    lines_in(harness, colour)
        == [[
            egui::pos2(surface.left() + inset, surface.bottom() - 0.5),
            egui::pos2(surface.right() - inset, surface.bottom() - 0.5),
        ]]
}

#[test]
fn the_pointer_shows_as_a_line_and_the_focus_as_a_line_or_a_pictures_ring() {
    for look in [TILE, SurfaceLook::Picture] {
        let mut harness = shown(look);
        let tokens = tokens::current(&harness.ctx);
        harness.get_by_label("Kernels").hover();
        harness.run();
        assert!(has_bottom_line(&harness, tokens.accent_soft), "{look:?}");
        assert_eq!(
            harness.output().platform_output.cursor_icon,
            CursorIcon::PointingHand
        );

        harness.key_press(Key::Tab);
        harness.run();
        assert!(harness.get_by_label("Kernels").is_focused());
        let rings = rims_in(&harness, tokens.decoration_focus);
        if matches!(look, SurfaceLook::Picture) {
            let picture = harness.get_by_label("Kernels").rect();
            assert_eq!(rings, [(picture, 2.0)]);
            assert_eq!(lines_in(&harness, tokens.accent_soft).len(), 0);
        } else {
            assert!(has_bottom_line(&harness, tokens.accent_tint));
            assert_eq!(rings, []);
        }

        harness.key_press(Key::Enter);
        harness.run();
        assert_eq!(*harness.state(), 1);
    }
}

#[test]
fn a_click_on_a_focused_picture_takes_its_ring_away() {
    let mut harness = shown(SurfaceLook::Picture);
    harness.key_press(Key::Tab);
    harness.run();
    harness.get_by_label("Kernels").click();
    harness.run();

    assert!(harness.get_by_label("Kernels").is_focused());
    let ink = tokens::current(&harness.ctx).decoration_focus;
    assert_eq!(rims_in(&harness, ink), []);
}

#[test]
fn a_tile_fills_under_the_keyboard_and_takes_a_click_on_its_content() {
    let mut harness = shown(TILE);
    let tokens = tokens::current(&harness.ctx);
    let tile = harness.get_by_label("Kernels").rect();
    assert_eq!(filled_rect(&harness, tokens.card_glass), Some(tile));

    harness.key_press(Key::Tab);
    harness.run();
    assert_eq!(filled_rect(&harness, tokens.button_hover), Some(tile));

    click_at(&mut harness, tile.center());
    assert_eq!(*harness.state(), 1);
}
