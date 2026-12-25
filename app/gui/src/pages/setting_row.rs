//! A row of a settings card: the words at the left, the control at the
//! right or below on a narrow window.

use egui::{Label, Sense, Ui, UiBuilder};
use toolbox_gui_kit::fonts::{BODY, SMALL, Weight};
use toolbox_gui_kit::widgets::{
    Place, Tone, Wrap, card_row, focus_as_keyboard, queued_tag, rich, split_row, status_dot,
    switch, title_line,
};
use toolbox_gui_kit::{UiExt as _, tokens};

/// Room for a switch at a row's right, a card gap apart from the words.
const SWITCH_ROOM: f32 = super::rows::SWITCH_WIDTH + tokens::Sizes::DEFAULT.card_gap;
/// The share of a row a wide control takes at most, so its words keep the
/// rest instead of wrapping beside empty room.
const WIDE_SHARE: f32 = 0.4;

/// The words of one row: its title and the lines it has besides.
#[derive(Clone, Copy, Debug)]
#[must_use = "the words show nothing until a row draws them"]
pub struct Words<'a> {
    title: &'a str,
    description: Option<&'a str>,
    note: Option<&'a str>,
    queued: Option<&'a str>,
    current: Option<&'a str>,
}

impl<'a> Words<'a> {
    pub const fn new(title: &'a str) -> Self {
        Self {
            title,
            description: None,
            note: None,
            queued: None,
            current: None,
        }
    }

    /// What the setting does, under the title.
    pub const fn description(mut self, description: &'a str) -> Self {
        self.description = Some(description);
        self
    }

    /// A warning below the other lines, when one is due.
    pub const fn note(mut self, note: Option<&'a str>) -> Self {
        self.note = note;
        self
    }

    /// The tag beside the title of a row whose change waits for Apply.
    pub const fn queued(mut self, queued: Option<&'a str>) -> Self {
        self.queued = queued;
        self
    }

    /// What the setting holds now, such as a chosen file, as a line under
    /// the description. A long one is cut with "…" and shows whole in a
    /// tooltip.
    pub const fn current(mut self, current: &'a str) -> Self {
        self.current = Some(current);
        self
    }
}

/// The switch of a [`switch_row`]. A disabled one shows `on` and takes no
/// click.
#[derive(Clone, Copy, Debug)]
pub struct Switch {
    pub on: bool,
    pub enabled: bool,
}

/// A setting whose control is a switch named by the row's title. A click
/// anywhere on the row flips it too, so its target is the whole row.
pub fn switch_row(ui: &mut Ui, place: Place, words: &Words<'_>, state: Switch) -> bool {
    focused_switch_row(ui, place, words, state, false)
}

/// [`switch_row`], whose switch takes the focus and shows it when `focus`
/// says so, for a link that leads to it.
pub fn focused_switch_row(
    ui: &mut Ui,
    place: Place,
    words: &Words<'_>,
    state: Switch,
    focus: bool,
) -> bool {
    let Switch { on, enabled } = state;
    let sense = if enabled && ui.is_enabled() {
        Sense::CLICK
    } else {
        Sense::hover()
    };

    // The row senses with its last frame's rect, under the switch, so a
    // click on the switch is the switch's alone.
    ui.scope_builder(UiBuilder::new().sense(sense), |ui| {
        let row_clicked = ui.response().clicked();
        let mut flipped = false;
        row(ui, place, words, SWITCH_ROOM, |ui| {
            flipped = ui
                .enabled_ui(enabled, |ui| {
                    let switch = switch(ui, on, words.title);
                    if focus {
                        focus_as_keyboard(ui.ctx(), switch.id);
                    }

                    switch.clicked()
                })
                .inner;
        });
        flipped || row_clicked
    })
    .inner
}

/// One setting: its words at the left, `control`, `width` wide, at the
/// right or below on a narrow window.
pub fn row(
    ui: &mut Ui,
    place: Place,
    words: &Words<'_>,
    width: f32,
    control: impl FnOnce(&mut Ui),
) {
    stated_row(ui, (place, None), words, width, control);
}

/// The width of a wide control, such as a list of menu entries, in a row of
/// the card `ui` lays out.
///
/// `setting_control_wide`, at most 40 % of the row. Take it once per row, so
/// the reserved room and the control agree.
pub fn wide_control(ui: &Ui) -> f32 {
    tokens::Sizes::DEFAULT
        .setting_control_wide
        .min(ui.available_width() * WIDE_SHARE)
}

/// A [`row`] with a state, such as "Running", as a dot beside the title,
/// the way the Services page shows a unit's.
pub fn stated_row(
    ui: &mut Ui,
    (place, state): (Place, Option<(&str, Tone)>),
    words: &Words<'_>,
    width: f32,
    control: impl FnOnce(&mut Ui),
) {
    card_row(ui, place, |ui| {
        split_row(
            ui,
            width,
            |ui| {
                let tokens = tokens::current(ui.ctx());
                let title = rich(ui, words.title, Weight::SemiBold, BODY, tokens.text);
                title_line(ui, Wrap::Wrapped, |ui| {
                    ui.label(title);
                    if let Some((state, tone)) = state {
                        status_dot(ui, state, tone);
                    }

                    if let Some(queued) = words.queued {
                        queued_tag(ui, queued, Tone::Accent);
                    }
                });

                if let Some(description) = words.description {
                    let description =
                        rich(ui, description, Weight::Regular, SMALL, tokens.secondary);

                    ui.add(Label::new(description).wrap());
                }

                if let Some(current) = words.current {
                    let shown = rich(ui, current, Weight::Medium, SMALL, tokens.text);
                    ui.add(Label::new(shown).truncate());
                }

                if let Some(note) = words.note {
                    let note = rich(ui, note, Weight::Medium, SMALL, tokens.warning);
                    ui.add(Label::new(note).wrap());
                }
            },
            control,
        );
    });
}

#[cfg(test)]
mod tests;
