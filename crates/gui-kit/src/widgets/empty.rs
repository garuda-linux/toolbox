//! What a page shows instead of its list: nothing to show, or a list
//! that could not be read with a way to read it again. Kirigami's
//! `PlaceholderMessage`: one monochrome icon, a heading, an explanation and
//! a button, all centred.

use egui::{Label, Response, Sense, Ui, vec2};

use super::buttons::PillButton;
use super::{ButtonKind, rich};
use crate::fonts::{BODY, SECTION_TITLE, Weight};
use crate::icons::{self, Icon};
use crate::theme::LARGE_SPACING;
use crate::tokens;

/// Kirigami's default placeholder icon, `iconSizes.huge` times 1.5.
const ICON: f32 = 96.0;
/// The button's `topMargin` on top of the column's spacing, a `gridUnit`.
const ACTION_GAP: f32 = 26.0;

/// `icon` above `title` and `body`, centred in the page, as Kirigami's
/// `PlaceholderMessage` lays them out. The icon only adorns the title, so
/// screen readers skip it.
pub fn empty_state(ui: &mut Ui, icon: Icon, title: &str, body: &str) -> Response {
    let tokens = tokens::current(ui.ctx());
    ui.add_space(tokens.sizes.block_gap);
    ui.vertical_centered(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(ICON, ICON), Sense::hover());
        let theme = icons::theme_in_use(ui.ctx());
        icon.image(ui.ctx(), theme.as_deref(), tokens.dim)
            .fit_to_exact_size(vec2(ICON, ICON))
            .paint_at(ui, rect);

        let heading = (!title.is_empty()).then(|| {
            ui.add_space(LARGE_SPACING);
            ui.add(
                Label::new(rich(
                    ui,
                    title,
                    Weight::Bold,
                    SECTION_TITLE,
                    tokens.secondary,
                ))
                .wrap(),
            )
        });

        if !body.is_empty() {
            ui.add_space(LARGE_SPACING);
            ui.add(Label::new(rich(ui, body, Weight::Plain, BODY, tokens.secondary)).wrap());
        }

        heading.unwrap_or_else(|| ui.allocate_response(vec2(0.0, 0.0), Sense::hover()))
    })
    .inner
}

/// An [`empty_state`] with a Soft button named `action` centred under
/// `body`, for a page that could not be read. Returns the button's
/// response.
pub fn empty_state_action(
    ui: &mut Ui,
    icon: Icon,
    title: &str,
    body: &str,
    action: &str,
) -> Response {
    _ = empty_state(ui, icon, title, body);
    ui.add_space(ACTION_GAP);
    ui.vertical_centered(|ui| PillButton::new(action, ButtonKind::Soft).show(ui))
        .inner
}
