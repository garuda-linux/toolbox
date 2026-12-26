//! The minutes field of the update checks.

use egui::Ui;
use toolbox_config::{MAX_MINUTES, MIN_MINUTES, Minutes, RefreshInterval};
use toolbox_gui_kit::widgets::{NumberCommit, NumberField};

/// What the last commit was held to.
#[derive(Debug, Default)]
pub(super) struct MinutesField {
    /// A typed value was refused and became this: a number outside the
    /// limits, or nothing at all.
    held: Option<Minutes>,
}

/// The name of the field and the unit shown inside it.
#[derive(Clone, Copy, Debug)]
pub struct FieldWords<'a> {
    pub name: &'a str,
    pub unit: &'a str,
}

impl MinutesField {
    pub const fn held(&self) -> Option<Minutes> {
        self.held
    }

    /// The field for `minutes` with `unit` inside it, named `name`.
    /// Returns the interval to save once Enter or leaving the field
    /// commits a number, or Up or Down steps it. Only digits can be typed.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        minutes: Minutes,
        FieldWords { name, unit }: FieldWords<'_>,
        width: f32,
    ) -> Option<RefreshInterval> {
        let mut value = minutes.get();
        let shown = NumberField::new(name, &mut value, MIN_MINUTES..=MAX_MINUTES)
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

        let saved = Minutes::nearest(kept.into());
        self.held = (saved.get() != asked).then_some(saved);

        // The note is drawn from `held` before the field, so the next frame
        // shows it.
        ui.ctx().request_repaint();
        Some(RefreshInterval::Every(saved))
    }
}
