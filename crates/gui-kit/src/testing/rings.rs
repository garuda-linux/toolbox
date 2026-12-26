use egui::{Color32, Rect, Shape};

/// The boxes the last frame outlined in `colour`.
pub fn rings_in<State>(harness: &egui_kittest::Harness<'_, State>, colour: Color32) -> Vec<Rect> {
    super::painted(harness)
        .into_iter()
        .filter_map(|shape| {
            if let Shape::Rect(rect) = shape
                && rect.stroke.color == colour
            {
                Some(rect.rect)
            } else {
                None
            }
        })
        .collect()
}
