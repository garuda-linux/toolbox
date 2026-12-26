use egui::{Key, Rect, Response, Sense, Ui, vec2};
use toolbox_gui_kit::icons::Icon;
use toolbox_gui_kit::widgets::{
    ButtonKind, PillButton, icon_button, icon_button_width, pill_width_with_icon, push_height,
};
use toolbox_gui_kit::{UiExt as _, icons};

use super::{ChangesState, Hold, back, popover_shows};
use crate::command::{CommandSender, UiCommand};
use crate::i18n;

/// The button before Apply. Show takes the place of Review while a plan
/// runs with the Console closed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Toggle {
    Review,
    Show,
}

/// How the [`Toggle`] draws: as its icon alone where its words would push
/// Apply out of the footer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Look {
    Words,
    Icon,
}

impl Toggle {
    /// As wide as its longest text, so the footer keeps its width as Review
    /// turns to Hide or to Show.
    fn width(self, ui: &Ui) -> f32 {
        let texts: &[&str] = match self {
            Self::Review => &["changes-review", "changes-hide"],
            Self::Show => &["changes-review", "changes-hide", "changes-show-console"],
        };

        texts
            .iter()
            .map(|id| pill_width_with_icon(ui, &i18n::text(ui.ctx(), id)))
            .fold(0.0, f32::max)
    }
}

impl Look {
    pub(super) fn fitting(ui: &Ui, toggle: Toggle) -> Self {
        if Self::Words.group_width(ui, toggle) <= ui.available_width() {
            Self::Words
        } else {
            Self::Icon
        }
    }

    /// The width of `toggle`, Apply and the gap between them, so the
    /// footer's group can sit at its right edge.
    pub(super) fn group_width(self, ui: &Ui, toggle: Toggle) -> f32 {
        let toggle_width = match self {
            Self::Words => toggle.width(ui),
            Self::Icon => icon_button_width(),
        };

        toggle_width + ui.spacing().item_spacing.x + apply_width(ui)
    }
}

fn apply_width(ui: &Ui) -> f32 {
    pill_width_with_icon(ui, &i18n::text(ui.ctx(), "changes-apply"))
}

/// Apply, or its empty place while the open list carries the one Apply, so
/// Review stays under the pointer as it turns to Hide.
pub(super) fn apply_or_place(
    ui: &mut Ui,
    open: bool,
    held: Option<&Hold>,
    commands: &CommandSender,
) -> Rect {
    if open {
        let size = vec2(apply_width(ui), push_height(ui));
        ui.allocate_exact_size(size, Sense::hover()).0
    } else {
        apply_button(ui, held, commands).rect
    }
}

fn toggle_button(ui: &mut Ui, toggle: Toggle, look: Look, text: &str, icon: Icon) -> Response {
    match look {
        Look::Words => {
            let width = toggle.width(ui);
            PillButton::new(text, ButtonKind::Soft)
                .at_least(width)
                .icon(icon)
                .show(ui)
        }
        Look::Icon => icon_button(ui, icon, text),
    }
}

pub(super) fn show_console_button(ui: &mut Ui, commands: &CommandSender, look: Look) -> Response {
    let text = i18n::text(ui.ctx(), "changes-show-console");
    let show = toggle_button(ui, Toggle::Show, look, &text, icons::UTILITIES_TERMINAL);
    if show.clicked() {
        commands.send(UiCommand::ToggleConsole);
    }

    show
}

pub(super) fn review_button(ui: &mut Ui, state: &mut ChangesState, look: Look) -> Response {
    let toggle = if state.open {
        "changes-hide"
    } else {
        "changes-review"
    };

    let text = i18n::text(ui.ctx(), toggle);
    let review = toggle_button(ui, Toggle::Review, look, &text, icons::DOCUMENT_PREVIEW);

    if review.clicked() {
        state.open = !state.open;
        state.dismissed |= !state.open;
        state.keyed = !review.clicked_by(egui::PointerButton::Primary);

        // The opener the popover gives the focus back to.
        // toolbox-lint: allow(raw-focus) A key had the focus on this button already, so its mark stays, and a click needs no mark.
        review.request_focus();
    }

    // A dialog over the popover hides it and takes the Escape.
    let escaped = popover_shows(ui.ctx()) && ui.input(|input| input.key_pressed(Key::Escape));

    if state.open && escaped {
        state.open = false;
        state.dismissed = true;
        back::left_by_keyboard(ui.ctx());
    }

    let open = state.open;
    ui.ctx()
        .accesskit_node_builder(review.id, |node| node.set_expanded(open));
    review
}

fn apply_button(ui: &mut Ui, held: Option<&Hold>, commands: &CommandSender) -> Response {
    let text = i18n::text(ui.ctx(), "changes-apply");
    let apply = apply_pill(ui, &text, held);
    if apply.clicked() {
        commands.send(UiCommand::Apply);
    }

    apply
}

/// A disabled button tells no screen reader why, so the reason goes into
/// its description as well as its tooltip.
pub(super) fn apply_pill(ui: &mut Ui, text: &str, held: Option<&Hold>) -> Response {
    let apply = ui
        .enabled_ui(held.is_none(), |ui| {
            PillButton::new(text, ButtonKind::Accent)
                .icon(icons::DIALOG_OK_APPLY)
                .show(ui)
        })
        .inner;

    let Some(pending) = held else {
        return apply;
    };

    let why = pending.text.clone();
    ui.ctx()
        .accesskit_node_builder(apply.id, |node| node.set_description(why.as_str()));
    apply.on_disabled_hover_text(why)
}
