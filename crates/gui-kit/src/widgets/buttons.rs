//! Buttons in five strengths and the frameless icon button.
//!
//! One rule for every page, so a button's weight tells what it does:
//!
//! - Soft is the default.
//! - One Primary per view at most: the action the view leads to, such as
//!   Copy Report. Equal peers stay Soft. A dialog is a view of its own.
//! - Accent is Apply alone, the button that changes the system. It keeps
//!   its fill under the focus, which shows as a ring, as the focus colour
//!   is the accent in most colour schemes.
//! - Danger for what cannot be taken back. KDE has no red button: it is a
//!   Breeze button, and the destructive icon and the question say what it
//!   does. So Danger draws as Soft. When a question guards it, the button
//!   that opens the question stays Soft and the question's answer is Danger.
//! - Ghost has no fill at rest and reads as a label, so pages do not use
//!   it for a lone action.
//!
//! Push and flat icon buttons follow Darkly 0.5.45: a 1 px outline on a
//! raised face, the face inset 2 px, the focus as the fill, and the sizes of
//! `pushButtonSizeFromContents` (darklystyle.cpp).

use egui::{Color32, CornerRadius, Rect, Response, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

mod flat;
pub(super) mod look;

pub(super) use flat::paint_small_button;
pub use flat::{ICON_PADDING, icon_button, icon_button_width, refresh_button_busy, sidebar_button};
use look::{accent_fill, press_overlay, push_fill, push_shadow, push_width, tool_fill};

use super::focus::{focus_from_keyboard, ring_on_fill};
use super::line;
use super::press::{Pointer, describe_button, first_click, hover_amount};
use super::top_light::paint_button_top_light;
use crate::fonts::{BODY, Weight};
use crate::icons::{self, Icon};
use crate::theme::{CONTROL_FRAME, CONTROL_RADIUS};
use crate::tokens::{self, Tokens};

/// Darkly's `ButtonHeight` (3), the margins above and below (12) and the
/// frame on both sides (4) sum to 19. One less keeps the height even on the
/// 16 px text.
pub(super) const BUTTON_EXTRA_HEIGHT: f32 = 18.0;
const ICON_SIZE: f32 = 16.0;
/// Darkly's `Button_ItemSpacing`, between a push button's icon and its text.
const ITEM_SPACING: f32 = 4.0;
/// A glyph whose picture has no size of its own.
pub const GLYPH: f32 = 18.0;
pub(super) const SMALL_BUTTON: f32 = 24.0;
pub const SMALL_GLYPH: f32 = 16.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonKind {
    /// Apply, on the solid accent.
    Accent,
    Primary,
    /// Other actions, on a field fill.
    Soft,
    /// Actions beside a primary one, without a fill until hovered.
    Ghost,
    Danger,
}

/// What a raised face shows. `sunken` draws it pressed, as a press or an
/// open dropdown list does. The ripple follows the pointer's own press.
#[derive(Clone, Copy, Debug)]
pub(super) struct FaceState {
    pub(super) sunken: bool,
    pub(super) pointer: Pointer,
    pub(super) focused: bool,
}

impl ButtonKind {
    /// The fill a button rests on: Darkly's button colour, or the default
    /// button's grey, which takes the place of the accent.
    const fn base(self, tokens: &Tokens) -> Color32 {
        match self {
            Self::Accent => tokens.accent_tint,
            Self::Primary => tokens.default_button,
            Self::Soft | Self::Danger => tokens.input,
            Self::Ghost => Color32::TRANSPARENT,
        }
    }

    fn focused_fill(self, tokens: &Tokens, pointer: Pointer, focused: bool) -> Color32 {
        match self {
            // Darkly's flat tool button.
            Self::Ghost => tool_fill(tokens, pointer, focused).unwrap_or(Color32::TRANSPARENT),
            Self::Accent => accent_fill(tokens.accent_tint, pointer),
            Self::Primary | Self::Soft | Self::Danger => {
                push_fill(tokens, self.base(tokens), pointer, focused)
            }
        }
    }

    /// Whether the fill under the pointer is the keyboard focus fill, which
    /// the text reads on. A flat button under the pointer takes the text
    /// colour's tint instead, and a press keeps the pressed fill.
    fn shows_focus_fill(self, pointer: Pointer, focused: bool) -> bool {
        focused
            && match self {
                Self::Accent => false,
                Self::Ghost => pointer == Pointer::Rest,
                Self::Primary | Self::Soft | Self::Danger => pointer != Pointer::Pressed,
            }
    }

    const fn raised(self) -> bool {
        !matches!(self, Self::Ghost)
    }

    /// A press shows at once, as the finger expects it.
    pub(super) fn now(self, ui: &Ui, response: &Response, tokens: &Tokens) -> Color32 {
        let pointer = Pointer::of(response);
        let focused = focus_from_keyboard(ui, response) && ui.is_enabled();
        if pointer == Pointer::Pressed {
            return self.focused_fill(tokens, pointer, focused);
        }

        let hover = hover_amount(ui, response, pointer);
        self.focused_fill(tokens, Pointer::Rest, focused)
            .lerp_to_gamma(self.focused_fill(tokens, Pointer::Hovered, focused), hover)
    }
}

/// A button with a text, drawn by [`PillButton::show`].
#[derive(Clone, Copy, Debug)]
#[must_use = "a button does nothing until it is shown"]
pub struct PillButton<'a> {
    text: &'a str,
    kind: ButtonKind,
    name: Option<&'a str>,
    width: f32,
    icon: Option<Icon>,
}

impl<'a> PillButton<'a> {
    pub const fn new(text: &'a str, kind: ButtonKind) -> Self {
        Self {
            text,
            kind,
            name: None,
            width: 0.0,
            icon: None,
        }
    }

    /// Screen readers hear `name`, for a row of buttons that would all say "Edit" or "Wiki".
    pub const fn named(mut self, name: &'a str) -> Self {
        self.name = Some(name);
        self
    }

    /// At least `width` wide, so the buttons of a list line up and one whose
    /// text changes keeps its size.
    pub const fn at_least(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// The standard icon before the text, as KDE's dialog buttons show
    /// theirs (`ButtonsHaveIcons`).
    pub const fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// For an action that runs at once instead of being queued. All of them
    /// wear one icon, so the two kinds are told apart at a glance.
    pub const fn runs_now(self) -> Self {
        self.icon(icons::SYSTEM_RUN)
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let response = pill(ui, self);

        match self.name {
            Some(name) => response.accessible_name(name),
            None => response,
        }
    }
}

/// How wide a [`PillButton`] with an icon draws `text`, for a layout that
/// places it before drawing.
pub fn pill_width_with_icon(ui: &Ui, text: &str) -> f32 {
    let galley = line(ui, text, Weight::Regular, BODY, Color32::PLACEHOLDER);
    push_width(galley.size().x + icon_run(), 0.0)
}

/// How far an icon pushes the text right: the icon and the gap after it.
const fn icon_run() -> f32 {
    ICON_SIZE + ITEM_SPACING
}

fn pill(ui: &mut Ui, button: PillButton<'_>) -> Response {
    let PillButton {
        text,
        kind,
        name: _,
        width,
        icon,
    } = button;

    let tokens = tokens::current(ui.ctx());
    let galley = line(ui, text, Weight::Regular, BODY, Color32::PLACEHOLDER);
    let run = if icon.is_some() { icon_run() } else { 0.0 };
    let size = vec2(push_width(galley.size().x + run, width), push_height(ui));

    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    describe_button(ui, &response, text);

    if ui.is_rect_visible(rect) {
        // A disabled Ui fades the button's own colours, the rule in
        // `press.rs`, so a Ghost stays without a fill.
        let pointer = Pointer::of(&response);
        let focused = focus_from_keyboard(ui, &response) && ui.is_enabled();
        let fill = kind.now(ui, &response, &tokens);
        let ink = if kind.shows_focus_fill(pointer, focused) {
            tokens.on_focus
        } else if kind == ButtonKind::Accent {
            tokens.on_accent
        } else {
            // Darkly draws every push button's text in the text colour.
            tokens.text
        };

        let face = rect.shrink(CONTROL_FRAME);
        let face = if pointer == Pointer::Pressed {
            face.translate(vec2(0.0, 1.0))
        } else {
            face
        };

        if kind.raised() {
            let state = FaceState {
                sunken: pointer == Pointer::Pressed,
                pointer,
                focused,
            };

            paint_push_face(ui, face, fill, state);
            if kind == ButtonKind::Accent && focused {
                ring_on_fill(ui, face, CONTROL_RADIUS, ink);
            }
        } else {
            ui.painter()
                .rect_filled(face, CornerRadius::same(CONTROL_RADIUS), fill);
        }

        // The icon and the text are centred together, as Breeze lays them out.
        let content = galley.size().x + run;
        let left = content.mul_add(-0.5, rect.center().x);
        if let Some(icon) = icon {
            let glyph = Rect::from_center_size(
                pos2(left + ICON_SIZE / 2.0, rect.center().y),
                vec2(ICON_SIZE, ICON_SIZE),
            );

            let theme = icons::theme_in_use(ui.ctx());
            icon.image(ui.ctx(), theme.as_deref(), ink)
                .fit_to_exact_size(vec2(ICON_SIZE, ICON_SIZE))
                .paint_at(ui, glyph);
        }

        let position = pos2(left + run, rect.center().y - galley.size().y / 2.0);
        ui.painter().galley(position, galley, ink);
    }

    first_click(response)
}

/// The face of a raised push button or a closed dropdown, `face` being
/// the widget less its frame, filled with `fill`: its shadow, the card
/// outline at rest and under the pointer, the top light and the ripple.
pub(super) fn paint_push_face(ui: &Ui, face: Rect, fill: Color32, state: FaceState) {
    let tokens = tokens::current(ui.ctx());
    let painter = ui.painter();
    let enabled = ui.is_enabled();
    let shadow_pointer = if state.sunken {
        Pointer::Pressed
    } else {
        state.pointer
    };

    if enabled {
        let shadow = push_shadow(&tokens, shadow_pointer, state.focused);
        painter.add(shadow.as_shape(face, CONTROL_RADIUS));
    }

    painter.rect_filled(face, CornerRadius::same(CONTROL_RADIUS), fill);

    // The edge a field draws too. A focus or press fill replaces it.
    if !state.focused && !state.sunken {
        painter.rect_stroke(
            face,
            CornerRadius::same(CONTROL_RADIUS),
            Stroke::new(1.0, tokens.card_outline),
            StrokeKind::Inside,
        );
    }

    if enabled {
        paint_button_top_light(painter, face, CONTROL_RADIUS);
    }

    if state.pointer == Pointer::Pressed {
        painter.rect_filled(face, CONTROL_RADIUS, press_overlay(&tokens));
    }
}

/// A push button's height in `ui`: its text plus 18 px. A line that holds
/// one grows to it (`text_block_height_with`).
pub fn push_height(ui: &Ui) -> f32 {
    super::list::text_line_height(ui, Weight::Regular, BODY) + BUTTON_EXTRA_HEIGHT
}

/// How wide a [`PillButton`] draws `text`, for a layout that places it
/// before drawing.
pub fn pill_width(ui: &Ui, text: &str) -> f32 {
    let galley = line(ui, text, Weight::Regular, BODY, Color32::PLACEHOLDER);
    push_width(galley.size().x, 0.0)
}

/// Ends a wrapped line that has no room for a [`PillButton`] of `text`.
///
/// Call it before a button inside `Ui::enabled_ui`, as that child never
/// wraps by itself.
pub fn break_before_pill(ui: &mut Ui, text: &str) {
    if ui.available_size_before_wrap().x < pill_width(ui, text) {
        ui.end_row();
    }
}

/// A row of pill buttons at the right end of the space, wrapped from its
/// left where they do not fit.
///
/// `widths` are the buttons `add` draws, as [`pill_width`] or
/// [`pill_width_with_icon`] gives them, so the row knows its width before it
/// draws them.
pub fn right_buttons<R>(ui: &mut Ui, widths: &[f32], add: impl FnOnce(&mut Ui) -> R) -> R {
    let gap = tokens::current(ui.ctx()).sizes.control_gap;
    let width = widths.iter().map(|width| width + gap).sum::<f32>() - gap;
    let lead = ui.available_width() - width;
    let row = |row: &mut Ui| {
        row.spacing_mut().item_spacing.x = gap;
        row.add_space(lead.max(0.0));
        add(row)
    };

    if lead < 0.0 {
        ui.horizontal_wrapped(row).inner
    } else {
        ui.horizontal(row).inner
    }
}
