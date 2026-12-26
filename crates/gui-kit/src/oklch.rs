//! Hue and lightness changes in OKLCH, the space designers scale colours
//! in. What is not changed stays put, so a moved colour keeps its weight
//! on the page.

#[cfg(test)]
mod tests;

use color::{ColorSpace as _, LinearSrgb, Oklab};
use egui::Color32;
use egui::ecolor::{gamma_u8_from_linear_f32, linear_f32_from_gamma_u8};

/// Steps of the search for the most chroma that still fits sRGB.
const FIT_STEPS: u32 = 16;

/// The hue angle of `colour` in degrees, 0 to 360, and its chroma.
pub fn hue_chroma(colour: Color32) -> (f32, f32) {
    let [_, green_red, blue_yellow] = to_oklab(colour);
    let hue = blue_yellow.atan2(green_red).to_degrees().rem_euclid(360.0);
    (hue, green_red.hypot(blue_yellow))
}

/// `colour` turned `degrees` round the hue wheel, with its lightness and
/// alpha kept. Where the turned colour leaves sRGB, its chroma is reduced
/// until it fits, so the hue stays where it was turned to.
pub fn shift_hue(colour: Color32, degrees: f32) -> Color32 {
    let [lightness, green_red, blue_yellow] = to_oklab(colour);
    let chroma = green_red.hypot(blue_yellow);
    let hue = blue_yellow.atan2(green_red) + degrees.to_radians();
    let (sin, cos) = hue.sin_cos();

    let fitted = fit([lightness, chroma * cos, chroma * sin]);
    let turned = to_srgb(oklab_to_linear(fitted));
    turned.gamma_multiply_u8(colour.a())
}

/// The OKLCH lightness of `colour`, 0 black to 1 white.
pub(crate) fn lightness(colour: Color32) -> f32 {
    to_oklab(colour)[0]
}

/// `colour` at `lightness`, its hue and alpha kept. Its chroma too, as
/// far as sRGB holds it at that lightness.
pub(crate) fn with_lightness(colour: Color32, lightness: f32) -> Color32 {
    let [_, green_red, blue_yellow] = to_oklab(colour);
    let fitted = fit([lightness.clamp(0.0, 1.0), green_red, blue_yellow]);
    to_srgb(oklab_to_linear(fitted)).gamma_multiply_u8(colour.a())
}

/// The opaque colour at OKLCH `lightness`, `chroma` and `hue` in degrees.
/// Where it leaves sRGB, its chroma is reduced until it fits, so its hue
/// and lightness stay.
pub(crate) fn from_oklch(lightness: f32, chroma: f32, hue: f32) -> Color32 {
    let (sin, cos) = hue.to_radians().sin_cos();
    let fitted = fit([lightness.clamp(0.0, 1.0), chroma * cos, chroma * sin]);
    to_srgb(oklab_to_linear(fitted))
}

fn to_oklab(colour: Color32) -> [f32; 3] {
    let linear = [colour.r(), colour.g(), colour.b()].map(linear_f32_from_gamma_u8);
    LinearSrgb::convert::<Oklab>(linear)
}

/// Linear `sRGB` of an `OKLab` colour, whether or not it fits `sRGB`.
fn oklab_to_linear(lab: [f32; 3]) -> [f32; 3] {
    Oklab::convert::<LinearSrgb>(lab)
}

/// The `OKLab` colour with the most chroma, at its lightness and hue, that
/// lies inside `sRGB`.
fn fit(lab: [f32; 3]) -> [f32; 3] {
    if fits(oklab_to_linear(lab)) {
        return lab;
    }

    let [lightness, green_red, blue_yellow] = lab;
    let at = |scale: f32| [lightness, green_red * scale, blue_yellow * scale];
    let (mut inside, mut outside) = (0.0_f32, 1.0_f32);
    for _ in 0..FIT_STEPS {
        let middle = inside.midpoint(outside);
        if fits(oklab_to_linear(at(middle))) {
            inside = middle;
        } else {
            outside = middle;
        }
    }

    at(inside)
}

fn fits(linear: [f32; 3]) -> bool {
    linear
        .iter()
        .all(|channel| (-1e-4..=1.0 + 1e-4).contains(channel))
}

#[expect(
    clippy::disallowed_methods,
    reason = "the colour is computed from the colour it turns, not written in the code"
)]
fn to_srgb(linear: [f32; 3]) -> Color32 {
    let [red, green, blue] = linear.map(gamma_u8_from_linear_f32);
    Color32::from_rgb(red, green, blue)
}
