//! The minutes field of the update checks.

use egui::Ui;
use toolbox_config::{MAX_MINUTES, MIN_MINUTES, RefreshInterval};
use toolbox_gui_kit::widgets::{NumberCommit, NumberField};

/// What the last commit was held to.
#[derive(Debug, Default)]
pub(super) struct MinutesField {
    /// A typed value was refused and became this: a number outside the
    /// limits, or nothing at all.
    held: Option<u16>,
}

impl MinutesField {
    pub const fn held(&self) -> Option<u16> {
        self.held
    }

    /// The field for `minutes` with `unit` inside it, named `name`.
    /// Returns the interval to save once Enter or leaving the field
    /// commits a number, or Up or Down steps it. Only digits can be typed.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        minutes: u16,
        (name, unit): (&str, &str),
        width: f32,
    ) -> Option<RefreshInterval> {
        let mut value = u32::from(minutes);
        let shown = NumberField::new(
            name,
            &mut value,
            u32::from(MIN_MINUTES)..=u32::from(MAX_MINUTES),
        )
        .width(width)
        .unit(unit)
        .show(ui);

        let (asked, kept) = match shown.commit? {
            NumberCommit::Set { asked, kept } => (asked, kept),
            NumberCommit::Cleared => {
                self.held = Some(minutes);
                return None;
            }
        };

        let interval = RefreshInterval::clamped(kept);
        let RefreshInterval::Minutes(saved) = interval else {
            return None;
        };

        self.held = (u32::from(saved) != asked).then_some(saved);

        // The note is drawn from `held` before the field, so the next frame
        // shows it.
        ui.ctx().request_repaint();
        Some(interval)
    }
}
