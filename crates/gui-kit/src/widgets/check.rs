//! The box and the path of a check mark, which a check row paints and
//! strokes in its slot, as Darkly's check box does.

use egui::{Color32, Pos2, Rect, vec2};

use super::press::Pointer;
use crate::tokens::{Tokens, darkly};

/// Darkly's `renderCheckBox` mark in its 16 px box.
const MARK: [(f32, f32); 3] = [(5.0, 8.5), (7.0, 11.0), (12.0, 5.0)];

/// Darkly's shadow under the mark, black at 100 of 255.
const MARK_SHADOW_OPACITY: f32 = 100.0 / 255.0;

/// The mark's path within `rect`, the 16 px box.
pub(super) fn mark(rect: Rect) -> [Pos2; 3] {
    MARK.map(|(x, y)| rect.min + vec2(x, y))
}

/// The fill of a check box as Darkly's `renderCheckBox` paints it. Darkly
/// draws no frame.
pub(super) fn box_fill(tokens: &Tokens, on: bool, pointer: Pointer) -> Color32 {
    let base = if on { tokens.accent_tint } else { tokens.input };
    if pointer.is_under() {
        darkly::lighter(base, 1.1)
    } else {
        base
    }
}

pub(super) fn mark_shadow(tokens: &Tokens) -> Color32 {
    tokens.shadow_shade.gamma_multiply(MARK_SHADOW_OPACITY)
}
