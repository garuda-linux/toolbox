mod options;
mod pill;

use egui::{
    Align, Color32, InnerResponse, Layout, Popup, PopupCloseBehavior, PopupKind, Rect, Response,
    Role, ScrollArea, Sense, Ui, WidgetInfo, vec2,
};
use options::{options_in, swatch_room};
use pill::{CHEVRON, CHEVRON_INSET, TEXT_INSET, paint_chevron, paint_pill};

use super::menu::{ITEM_INSET, MENU_WIDTH, hand_back, item_height, menu_glass, note_open};
use super::{Choice, line, push_height};
use crate::fonts::{BODY, Weight};
use crate::theme::show_scroll;
use crate::tokens;

/// The widest an open list grows for a long option, such as a shell's
/// whole store path, before it cuts the option.
pub(super) const LIST_MAX_WIDTH: f32 = MENU_WIDTH * 2.0;
/// Between the pill and its open list, and between the list and the
/// window edge.
const PILL_GAP: f32 = 6.0;
/// The outline of the list's glass, outside its padding.
const LIST_STROKE: f32 = 1.0;

#[derive(Clone, Copy, Debug)]
#[must_use = "a dropdown shows nothing until `show` is called"]
pub struct Select<'a> {
    label: &'a str,
    /// Each name with the colours shown before it, window, text and
    /// accent in that order. The chosen one shows in the closed pill too.
    options: &'a [(&'a str, Option<[Color32; 3]>)],
    selected: Option<usize>,
    placeholder: Option<&'a str>,
    /// Shown left of the pill, for a dropdown whose purpose the page
    /// does not say otherwise, such as a sort.
    caption: Option<&'a str>,
    /// More about the chosen option than its short name, such as a
    /// shell's whole path, on hover and for screen readers.
    detail: Option<&'a str>,
    width: f32,
}

impl<'a> Select<'a> {
    pub const fn new(label: &'a str, options: &'a [(&'a str, Option<[Color32; 3]>)]) -> Self {
        Self {
            label,
            options,
            selected: None,
            placeholder: None,
            caption: None,
            detail: None,
            width: MENU_WIDTH,
        }
    }

    pub const fn selected(mut self, selected: Option<usize>) -> Self {
        self.selected = selected;
        self
    }

    pub const fn placeholder(mut self, placeholder: &'a str) -> Self {
        self.placeholder = Some(placeholder);
        self
    }

    pub const fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    pub const fn detail(mut self, detail: Option<&'a str>) -> Self {
        self.detail = detail;
        self
    }

    pub const fn caption(mut self, caption: &'a str) -> Self {
        self.caption = Some(caption);
        self
    }

    /// The pill width that shows the widest of `texts` whole, padding and
    /// chevron included, up to the widest an open list grows. For a
    /// [`Self::width`] whose options must not be cut.
    pub fn fitting_width<'t>(ui: &Ui, texts: impl IntoIterator<Item = &'t str>) -> f32 {
        let tokens = tokens::current(ui.ctx());
        let widest = texts
            .into_iter()
            .map(|text| {
                line(ui, text, Weight::Medium, BODY, Color32::PLACEHOLDER)
                    .size()
                    .x
            })
            .fold(0.0, f32::max);

        let chrome = TEXT_INSET + CHEVRON_INSET + CHEVRON / 2.0 + tokens.sizes.text_to_icon;
        (widest + chrome).min(LIST_MAX_WIDTH)
    }

    pub(super) fn full_width(&self, ui: &Ui) -> f32 {
        self.caption.map_or(self.width, |caption| {
            let tokens = tokens::current(ui.ctx());
            let galley = line(ui, caption, Weight::Regular, BODY, tokens.secondary);
            galley.size().x + tokens.sizes.tight_gap + self.width
        })
    }

    /// Returns the option picked this frame, also when it is the chosen
    /// one.
    pub fn show(self, ui: &mut Ui) -> Choice<usize> {
        let Some(caption) = self.caption else {
            return self.pill(ui);
        };

        // Caption first whatever way the row runs, so it reads before the
        // pill it names. The pill carries the name for screen readers.
        let size = vec2(self.full_width(ui), push_height(ui));
        ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let tokens = tokens::current(ui.ctx());
            let galley = line(ui, caption, Weight::Regular, BODY, tokens.secondary);
            let (rect, _) = ui.allocate_exact_size(galley.size(), Sense::hover());
            ui.painter().galley(rect.min, galley, tokens.secondary);

            // A label and its dropdown form one group, closer than toolbar groups.
            ui.add_space(tokens.sizes.tight_gap);
            self.pill(ui)
        })
        .inner
    }

    fn pill(self, ui: &mut Ui) -> Choice<usize> {
        let Self {
            label,
            options,
            selected,
            placeholder,
            caption: _,
            detail,
            width,
        } = self;

        let chosen = selected.and_then(|index| options.get(index)).copied();
        let shown = chosen.map(|(name, _)| name).or(placeholder);

        let height = push_height(ui);
        let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
        response.widget_info(|| {
            let mut info = WidgetInfo::labeled(Role::ComboBox, ui.is_enabled(), label);
            info.current_text_value = shown.map(str::to_owned);
            info
        });

        // AT-SPI has no text value, so Orca reads the choice as the description.
        if let Some(said) = detail.or(shown) {
            ui.ctx()
                .accesskit_node_builder(response.id, |node| node.set_description(said));
        }

        // The value is whole for screen readers already, a tooltip shows
        // it whole to the eye when the pill cut it, or its detail.
        let swatch = chosen.and_then(|(_, swatch)| swatch);
        let key = Popup::default_response_id(&response);
        let sunken = ui.is_enabled() && Popup::is_id_open(ui.ctx(), key);
        let text = shown.unwrap_or_default();
        let cut = paint_pill(ui, &response, rect, text, (swatch, sunken));
        let response = match (detail, cut) {
            (Some(detail), _) => response.on_hover_ui(|tip| _ = tip.label(detail)),
            (None, true) => response.on_hover_ui(|tip| _ = tip.label(text)),
            (None, false) => response,
        };

        let opened = list(ui, &response, options, selected);

        // Read after the list ran, which opens or closes it this frame.
        let open = ui.is_enabled() && Popup::is_id_open(ui.ctx(), key);
        paint_chevron(ui, &response, open);
        ui.ctx()
            .accesskit_node_builder(response.id, |node| node.set_expanded(open));

        // After the chevron, which turns at once for the Escape spent here.
        let picked = opened.and_then(|closing| {
            hand_back(ui, &closing.response, closing.inner.is_some(), &response);
            closing.inner
        });

        Choice {
            response,
            value: picked,
        }
    }
}

/// How wide the open list is: as wide as its pill or its widest option,
/// at most [`LIST_MAX_WIDTH`]. A wider option is cut.
fn list_width(ui: &Ui, pill: f32, options: &[(&str, Option<[Color32; 3]>)]) -> f32 {
    let widest = options
        .iter()
        .map(|(option, _)| {
            line(ui, option, Weight::SemiBold, BODY, Color32::PLACEHOLDER)
                .size()
                .x
        })
        .fold(0.0, f32::max);

    let padding = tokens::current(ui.ctx()).sizes.list_padding.sum().x;
    let chrome = (ITEM_INSET + LIST_STROKE).mul_add(2.0, padding);
    let wanted = widest + chrome + swatch_room(options);
    wanted.clamp(pill, LIST_MAX_WIDTH.max(pill))
}

/// How tall the options may grow before they scroll: the room on the
/// roomier side of `pill`, so the popup flips above when that is larger.
fn list_height(ui: &Ui, pill: Rect) -> f32 {
    let window = ui.ctx().content_rect();
    let padding = tokens::current(ui.ctx()).sizes.list_padding.sum().y;
    let room = (window.bottom() - pill.bottom()).max(pill.top() - window.top());
    let chrome = LIST_STROKE.mul_add(2.0, PILL_GAP.mul_add(2.0, padding));
    (room - chrome).max(item_height(ui))
}

/// The open list under `pill`.
fn list(
    ui: &Ui,
    pill: &Response,
    options: &[(&str, Option<[Color32; 3]>)],
    selected: Option<usize>,
) -> Option<InnerResponse<Option<usize>>> {
    let key = Popup::default_response_id(pill);
    let scrolled_id = key.with("scrolled");
    let open = Popup::is_id_open(ui.ctx(), key) || pill.clicked();

    // A popup is an area of its own, so it stays usable over a disabled page.
    // A closed list need not measure its options for its width.
    if !ui.is_enabled() || !open {
        ui.data_mut(|data| data.remove::<bool>(scrolled_id));

        return None;
    }

    let glass = menu_glass(ui);
    let height = list_height(ui, pill.rect);

    // A menu, so egui walks its options with the arrow keys.
    Popup::from_toggle_button_response(pill)
        .kind(PopupKind::Menu)
        .close_behavior(PopupCloseBehavior::CloseOnClick)
        .gap(PILL_GAP)
        .width(list_width(ui, pill.rect.width(), options))
        .frame(glass.frame())
        .show(|popup| {
            note_open(popup.ctx(), key);

            // Once per opening, and not in the sizing pass, which lays the
            // list out unseen and scrolls nothing.
            let reveal = !popup.is_sizing_pass()
                && popup.data(|data| data.get_temp::<bool>(scrolled_id).is_none());

            if reveal {
                popup.data_mut(|data| data.insert_temp(scrolled_id, true));
            }

            glass.inside(popup, |inside| {
                show_scroll(
                    inside,
                    ScrollArea::vertical()
                        .max_height(height)
                        .auto_shrink([false, true]),
                    |list| options_in(list, pill.id, options, selected, reveal),
                )
                .inner
            })
        })
}
