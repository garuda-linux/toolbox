//! The hole a translucent blur fills: egui clears rectangles alone, so a
//! rounded corner is cleared in rows of one pixel.

#[cfg(test)]
mod tests;

use egui::{CornerRadius, Rect, Shape, pos2};

/// Clears what was painted in `rect`. A pixel its corners only touch
/// keeps the page, as the blur's soft edge blends into it.
pub(super) fn hole(rect: Rect, corners: CornerRadius, pixels_per_point: f32) -> Shape {
    if corners == CornerRadius::ZERO {
        return Shape::Clear(rect);
    }

    let pixel = pixels_per_point.recip();
    let top = f32::from(corners.nw.max(corners.ne));
    let bottom = f32::from(corners.sw.max(corners.se));
    let body = Rect::from_min_max(
        pos2(rect.left(), rect.top() + top),
        pos2(rect.right(), rect.bottom() - bottom),
    );

    let upper = rows(top, pixel).map(|depth| {
        let y = rect.top() + depth;
        row(rect, [corners.nw, corners.ne], depth, pixel, [y, y + pixel])
    });

    let lower = rows(bottom, pixel).map(|depth| {
        let y = rect.bottom() - depth;
        row(rect, [corners.sw, corners.se], depth, pixel, [y - pixel, y])
    });

    Shape::Vec(
        upper
            .chain([body])
            .chain(lower)
            .filter(Rect::is_positive)
            .map(Shape::Clear)
            .collect(),
    )
}

pub(super) fn is_hole(shape: &Shape) -> bool {
    let clears = |part: &Shape| matches!(part, Shape::Clear(_));
    if let Shape::Vec(shapes) = shape {
        return !shapes.is_empty() && shapes.iter().all(clears);
    }

    clears(shape)
}

/// How far each row of pixels lies from the edge, up to `radius`.
fn rows(radius: f32, pixel: f32) -> impl Iterator<Item = f32> {
    (0_u16..)
        .map(move |row| f32::from(row) * pixel)
        .take_while(move |depth| *depth < radius)
}

fn row(
    rect: Rect,
    [left, right]: [u8; 2],
    depth: f32,
    pixel: f32,
    [top, bottom]: [f32; 2],
) -> Rect {
    Rect::from_min_max(
        pos2(rect.left() + inset(left, depth, pixel), top),
        pos2(rect.right() - inset(right, depth, pixel), bottom),
    )
}

/// How far a corner's arc is in from the side at `depth` from the edge,
/// in whole pixels.
fn inset(radius: u8, depth: f32, pixel: f32) -> f32 {
    let radius = f32::from(radius);
    let rise = (radius - depth).max(0.0);
    let arc = radius - rise.mul_add(-rise, radius * radius).max(0.0).sqrt();

    (arc / pixel).ceil() * pixel
}
