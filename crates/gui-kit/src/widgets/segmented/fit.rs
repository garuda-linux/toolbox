//! Tabs in less room than their names take.

use std::sync::Arc;

use egui::{Color32, Galley, Ui};

use super::super::text::cut;
use super::super::{line, rich};
use super::{TAB_MARGIN_X, segment_width, total_width};
use crate::fonts::{BODY, Weight};

pub(super) fn label_galley(ui: &Ui, label: &str) -> Arc<Galley> {
    line(ui, label, Weight::SemiBold, BODY, Color32::PLACEHOLDER)
}

/// The names of the tabs and the widths of the tabs, which take up to
/// `room`. Only the longest names are cut, all to one width.
pub(super) fn fitted(ui: &Ui, labels: &[&str], room: f32) -> (Vec<Arc<Galley>>, Vec<f32>) {
    let whole: Vec<_> = labels.iter().map(|label| label_galley(ui, label)).collect();

    let widths: Vec<f32> = whole.iter().map(|galley| segment_width(galley)).collect();
    let overlap = widths.iter().sum::<f32>() - total_width(&widths);
    let widest = widest(&widths, room + overlap);
    let text = TAB_MARGIN_X.mul_add(-2.0, widest).max(0.0);

    let galleys = whole
        .into_iter()
        .zip(labels)
        .map(|(galley, label)| {
            if galley.size().x <= text {
                return galley;
            }

            let words = rich(ui, label, Weight::SemiBold, BODY, Color32::PLACEHOLDER);
            cut(ui, words, text)
        })
        .collect();

    let widths = widths.iter().map(|width| width.min(widest)).collect();
    (galleys, widths)
}

/// The width no tab may pass for all of them to stay in `room`.
fn widest(widths: &[f32], room: f32) -> f32 {
    let mut sorted = widths.to_vec();
    sorted.sort_by(f32::total_cmp);

    let mut left = room;
    for (tabs, width) in (1_u16..=u16::MAX).take(sorted.len()).rev().zip(sorted) {
        let share = left / f32::from(tabs);

        // Half a point of slack: a room measured from the same tabs may
        // come out a rounding short.
        if width > share + 0.5 {
            return share.max(0.0);
        }

        left -= width;
    }

    f32::INFINITY
}
