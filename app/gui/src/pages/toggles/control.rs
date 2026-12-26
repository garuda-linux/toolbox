//! The control at the right of a catalog row.
//!
//! A page that mixes settings and packages shows a button on every row:
//! Enable or Disable for a setting or a service, Install, Remove or
//! Unqueue for a package. System Tweaks holds settings alone and keeps its
//! switches. Discover's and Kernels' rows use it too.

use egui::Ui;
use egui::text::{LayoutJob, TextWrapping};
use toolbox_core::features::toggles::shown::{Control, Entry};
use toolbox_gui_kit::UiExt as _;
use toolbox_gui_kit::widgets::{
    ButtonKind, PillButton, RowState, icon_button_width, pill_width, switch,
};
use toolbox_plan::Toggle;

use crate::catalogs::CatalogId;
use crate::i18n;
use crate::i18n::Arg;
use crate::pages::rows::SWITCH_WIDTH;

/// How many lines of its description a row shows before it cuts.
pub const DESCRIPTION_LINES: u8 = 2;
const BUTTONS: [&str; 5] = [
    "packages-install",
    "packages-remove",
    "packages-take-back",
    "toggles-enable",
    "toggles-disable",
];

#[derive(Clone, Copy, Debug)]
pub struct Shown<'row> {
    pub control: Control,
    pub on: bool,
    pub title: &'row str,
    pub enabled: bool,
    /// Neither the system nor the queue says whether it is on.
    pub unknown: bool,
    pub setting: Setting,
}

/// How a row shows a setting. A page that mixes settings and packages
/// gives a setting a button too, so every row looks alike.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Setting {
    Switch,
    Button,
}

/// System Tweaks lists only settings, the other pages packages too.
pub(super) fn setting(catalog: CatalogId) -> Setting {
    if catalog == CatalogId::Settings {
        Setting::Switch
    } else {
        Setting::Button
    }
}

/// The control of `entry` on `catalog`'s page. System Tweaks' entries are
/// settings even where a package makes them, so they keep their switch.
pub const fn of(catalog: CatalogId, entry: &Entry<'_>) -> Control {
    match catalog {
        CatalogId::Settings => Control::Switch,
        CatalogId::Components | CatalogId::Gaming | CatalogId::Setup => entry.control(),
    }
}

/// The id of the text beside the title of an entry whose `wish` waits:
/// a package installs or removes, a setting turns on or off.
pub const fn queued_text(wish: Toggle, control: Control) -> &'static str {
    match (control, wish) {
        (Control::Switch, Toggle::On) => "toggles-turns-on",
        (Control::Switch, Toggle::Off) => "toggles-turns-off",
        (Control::Install | Control::Remove | Control::TakeBack, Toggle::On) => {
            "common-installs-with-apply"
        }
        (Control::Install | Control::Remove | Control::TakeBack, Toggle::Off) => {
            "common-removes-with-apply"
        }
    }
}

/// Cuts a description after [`DESCRIPTION_LINES`]. Its tooltip and
/// screen readers keep it whole.
pub fn cut(description: LayoutJob) -> LayoutJob {
    cut_to(description, DESCRIPTION_LINES)
}

/// Cuts a description after `lines` lines, for a row beside a details pane,
/// which has room for fewer lines than a full-width row.
pub fn cut_to(mut description: LayoutJob, lines: u8) -> LayoutJob {
    description.wrap = TextWrapping {
        max_rows: usize::from(lines),
        ..TextWrapping::default()
    };

    description
}

/// How wide the row's menu button and its control are together. Every
/// button of a page is as wide as the widest text, so the descriptions
/// of all rows end at one x.
pub fn width(ui: &Ui, control: Control, setting: Setting) -> f32 {
    let menu = icon_button_width() + ui.tokens().sizes.control_gap;
    match control {
        Control::Switch if setting == Setting::Switch => menu + SWITCH_WIDTH,
        Control::Switch | Control::Install | Control::Remove | Control::TakeBack => {
            menu + button_width(ui)
        }
    }
}

/// Whether the button of the details pane was pressed. It is the row's
/// button, so both take the same press.
pub fn press(ui: &mut Ui, shown: Shown<'_>) -> bool {
    button(ui, shown).clicked()
}

/// Returns whether the row asks for its change: a click on it, or Space on
/// its focused row. A pointer click on the empty part of a row flips a
/// switch but presses no button.
pub fn show(ui: &mut Ui, shown: Shown<'_>, state: &RowState) -> bool {
    let response = match shown.control {
        Control::Switch if shown.setting == Setting::Switch => {
            // An unread state is no state to flip: the switch shows off and
            // rests, and the row says why.
            let on = shown.on && !shown.unknown;
            ui.enabled_ui(shown.enabled && !shown.unknown, |ui| {
                switch(ui, on, shown.title)
            })
            .inner
        }
        Control::Switch | Control::Install | Control::Remove | Control::TakeBack => {
            button(ui, shown)
        }
    };

    // The page banner says it once to the eye, a screen reader hears it
    // on the row it reads.
    if shown.unknown {
        let unknown = i18n::text(ui.ctx(), "toggles-state-unknown");
        ui.ctx()
            .accesskit_node_builder(response.id, |node| node.set_description(unknown));
    }

    let asked = match shown.control {
        Control::Switch if shown.setting == Setting::Switch => state.toggle,
        Control::Switch | Control::Install | Control::Remove | Control::TakeBack => state.pressed(),
    };

    response.clicked() || (asked && shown.enabled && !shown.unknown)
}

fn button(ui: &mut Ui, shown: Shown<'_>) -> egui::Response {
    let id = match shown.control {
        Control::Remove => "packages-remove",
        Control::TakeBack => "packages-take-back",
        Control::Install => "packages-install",
        Control::Switch if shown.on => "toggles-disable",
        Control::Switch => "toggles-enable",
    };

    let ctx = ui.ctx().clone();
    let text = i18n::text(&ctx, id);
    let name = i18n::text_with(
        &ctx,
        "packages-action-name",
        &[
            ("action", Arg::from(&*text)),
            ("name", Arg::from(shown.title)),
        ],
    );

    let width = button_width(ui);
    ui.enabled_ui(shown.enabled, |ui| {
        PillButton::new(&text, ButtonKind::Soft)
            .at_least(width)
            .show(ui)
    })
    .inner
    .accessible_name(name)
}

/// The width of the widest button text, which every row button takes.
pub fn button_width(ui: &Ui) -> f32 {
    BUTTONS
        .iter()
        .map(|id| pill_width(ui, &i18n::text(ui.ctx(), id)))
        .fold(0.0_f32, f32::max)
}
