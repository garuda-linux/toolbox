use egui::{CornerRadius, Rect, Shape, pos2, vec2};

use super::{hole, is_hole};

fn sheet() -> Rect {
    Rect::from_min_size(pos2(10.0, 20.0), vec2(200.0, 100.0))
}

fn cleared(shape: &Shape) -> Vec<Rect> {
    if let Shape::Vec(shapes) = shape {
        return shapes.iter().flat_map(cleared).collect();
    }

    if let Shape::Clear(rect) = shape {
        vec![*rect]
    } else {
        Vec::new()
    }
}

fn clears(shape: &Shape, x: f32, y: f32) -> bool {
    cleared(shape).iter().any(|rect| rect.contains(pos2(x, y)))
}

#[test]
fn a_square_surface_is_cleared_whole() {
    let hole = hole(sheet(), CornerRadius::ZERO, 1.0);
    assert_eq!(cleared(&hole), vec![sheet()]);
}

#[test]
fn a_round_corner_keeps_the_page_outside_its_arc() {
    let corners = CornerRadius {
        nw: 12,
        ne: 12,
        sw: 0,
        se: 0,
    };

    for scale in [1.0, 1.5, 2.0] {
        let hole = hole(sheet(), corners, scale);
        assert!(!clears(&hole, 10.5, 20.5), "the top left corner, {scale}");
        assert!(!clears(&hole, 209.5, 20.5), "the top right one, {scale}");
        assert!(clears(&hole, 110.0, 20.2), "the top edge, {scale}");
        assert!(clears(&hole, 15.0, 25.0), "inside the arc, {scale}");
        assert!(clears(&hole, 10.5, 119.5), "the square corner, {scale}");
    }
}

#[test]
fn a_hole_is_told_from_what_is_painted() {
    assert!(is_hole(&hole(sheet(), CornerRadius::ZERO, 1.0)));
    assert!(is_hole(&hole(sheet(), CornerRadius::same(8), 1.0)));
    assert!(!is_hole(&Shape::Noop));
    assert!(!is_hole(&Shape::Vec(Vec::new())));
}
