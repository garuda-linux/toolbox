//! The queued changes: a footer toolbar under the page while there are
//! any, as KDE's footer of a settings module, with the count, Review and
//! Apply, and a popover above it that lists them, each with its own remove
//! button, and removes all after a question.

mod apply_focus;
mod back;
mod bar;
mod build;
mod buttons;
mod clear;
mod held;
mod place;
mod rows;

use std::borrow::Cow;

use egui::{
    Context, CornerRadius, Frame, Id, LayerId, Popup, PopupCloseBehavior, PopupKind, Rect,
    RectAlign, Stroke, Ui, vec2,
};
use toolbox_core::ChangeView;
use toolbox_gui_kit::fonts::{SMALL, Weight};
use toolbox_gui_kit::frost::{self, Glass};
use toolbox_gui_kit::motion::{self, Timing};
use toolbox_gui_kit::theme::{POPOVER_RADIUS, show_scroll};
use toolbox_gui_kit::widgets::{ButtonKind, PillButton, rich, scroll_by_page_keys};
use toolbox_gui_kit::{UiExt as _, tokens};
use toolbox_plan::PackageName;

pub use self::apply_focus::focus_apply_on_open;
pub use self::back::give_back;
pub use self::bar::footer;
use self::bar::{arrival, count_label, count_least};
pub use self::build::BuildNote;
use self::buttons::{Look, Toggle, apply_or_place, apply_pill, review_button};
use self::clear::ask_to_clear;
pub use self::held::HoldReason;
use self::held::unread;
use self::place::{Fit, place};
use super::PANE_TITLE;
use crate::command::{CommandSender, PackagesCommand, UiCommand};
use crate::i18n;
use crate::i18n::Arg;

#[derive(Debug, Default)]
pub struct ChangesState {
    pub open: bool,
    /// A key opened the popover, so it shows at once rather than rising.
    pub keyed: bool,
    pub clear: Clear,
    /// The popover closed since the app last took this, by Review, Escape or
    /// a click beside it. A waiting Apply is dropped then.
    pub dismissed: bool,
}

/// Whether removing every change waits for the user's yes. The app sets it,
/// and the question shows over the window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Clear {
    #[default]
    Unasked,
    Asking,
}

impl ChangesState {
    /// Whether the popover closed since the last call.
    pub const fn take_dismissed(&mut self) -> bool {
        core::mem::replace(&mut self.dismissed, false)
    }
}

/// Why Apply waits, and the sentence it shows. The sentence names the
/// packages a build waits for, so it is built with its arguments.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hold {
    pub reason: HoldReason,
    pub text: String,
}

#[derive(Clone, Copy, Debug)]
pub struct Queued<'view> {
    pub changes: &'view [ChangeView],
    pub held: Option<&'view Hold>,
    /// The notes of the queued AUR builds, by package name.
    pub notes: &'view [(PackageName, BuildNote)],
    pub running: bool,
    /// The run is the queue's own, not one of a page beside it.
    pub applying: bool,
    pub console_open: bool,
}

/// Where the popover rises from.
#[derive(Clone, Copy, Debug)]
struct Anchor {
    review: Rect,
    parent: LayerId,
    rise: f32,
}

fn count_words(ctx: &Context, count: usize, applying: bool) -> Cow<'static, str> {
    let id = if applying {
        "changes-running"
    } else {
        "changes-pill"
    };

    i18n::text_with(ctx, id, &[("count", Arg::from(count))])
}

/// The least width [`inline`] takes: Review as its icon and Apply. The count
/// gives way.
pub(super) fn inline_least(ui: &Ui, queued: Queued<'_>) -> f32 {
    if queued.changes.is_empty() || queued.running {
        0.0
    } else {
        Look::Icon.group_width(ui, Toggle::Review)
    }
}

/// In the Console's header while it is open, so nothing floats over the
/// rows above it: the count, Review and Apply. Review draws as its icon and
/// the count goes where they would not fit, as in the footer. A click on
/// Apply here closes the open list, which would drop the Apply again.
pub(super) fn inline(
    ui: &mut Ui,
    queued: Queued<'_>,
    state: &mut ChangesState,
    commands: &CommandSender,
) {
    if queued.changes.is_empty() {
        *state = ChangesState::default();
        return;
    }

    let ctx = ui.ctx().clone();
    let look = Look::fitting(ui, Toggle::Review);
    let buttons = if queued.running {
        0.0
    } else {
        ui.spacing().item_spacing.x + look.group_width(ui, Toggle::Review)
    };

    let room = ui.available_width() - buttons;
    if room >= count_least(ui, queued) {
        count_label(ui, queued, room);
    }

    // A running plan cannot take another, and its header is full already.
    if queued.running {
        state.open = false;
        return;
    }

    let review = review_button(ui, state, look).rect;
    let rect = review | apply_or_place(ui, state.open, queued.held, commands);

    arrival::shield(ui, rect, "console");
    overlays(&ctx, (rect, ui.layer_id()), queued, state, commands);
}

fn overlays(
    ctx: &Context,
    anchor: (Rect, LayerId),
    queued: Queued<'_>,
    state: &mut ChangesState,
    commands: &CommandSender,
) {
    let Queued {
        changes: list,
        held,
        notes,
        running: _,
        applying: _,
        console_open: _,
    } = queued;

    // It rises from Review while egui fades it in. Closed, it goes at once,
    // and the next opening starts low again. A key's opening does not rise.
    let id = popover_id();
    if state.open && core::mem::take(&mut state.keyed) {
        motion::settle(ctx, id.with("shown"), true);
        apply_focus::focus_inside(ctx);
    }

    let timing = Timing::new(motion::POPOVER_ENTER, 0.0);
    let shown = motion::presence(ctx, id.with("shown"), state.open, timing);

    // egui puts every popup on the dialogs' layer, so over a dialog the
    // popover steps aside. It stays open and comes back after it.
    let dialog =
        state.clear == Clear::Asking || ctx.memory(|memory| memory.top_modal_layer().is_some());

    if state.open && !dialog {
        back::popover_shown(ctx);
        let rise = (1.0 - shown) * motion::POPOVER_RISE;
        popover_at(
            ctx,
            Anchor {
                review: anchor.0,
                parent: anchor.1,
                rise,
            },
            list,
            held,
            notes,
            &mut state.open,
            commands,
        );

        // egui closes it on a click beside it, which drops a waiting Apply.
        state.dismissed |= !state.open;
    }

    if state.clear == Clear::Asking {
        ask_to_clear(ctx, list.len(), &mut state.clear, commands);
    }
}

/// The popover above or below `review`, `rise` points from its resting
/// place toward Review. egui closes it on a click beside it and on Escape.
fn popover_at(
    ctx: &Context,
    Anchor {
        review,
        parent,
        rise,
    }: Anchor,
    list: &[ChangeView],
    held: Option<&Hold>,
    notes: &[(PackageName, BuildNote)],
    open: &mut bool,
    commands: &CommandSender,
) {
    let sizes = tokens::current(ctx).sizes;
    let fit_id = popover_id().with("fit");
    let fit = ctx
        .data(|data| data.get_temp::<Fit>(fit_id))
        .unwrap_or_default();

    // Its own choice of side, as egui's would not shorten the list where
    // neither side has room.
    let placed = place(review, ctx.content_rect(), fit, sizes.popover_gap);
    let (align, toward) = if placed.above {
        (RectAlign::TOP_END, rise)
    } else {
        (RectAlign::BOTTOM_END, -rise)
    };

    let glass = glass(ctx);
    let anchor = review.translate(vec2(0.0, toward));
    let popup = Popup::new(popover_id(), ctx.clone(), anchor, parent)
        .align(align)
        .align_alternatives(&[])
        .gap(sizes.popover_gap)
        .frame(glass.frame())
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .open_bool(open)
        .show(|ui| {
            glass.inside(ui, |ui| {
                popover(ui, list, held, notes, placed.list, commands)
            })
        });

    if let Some(shown) = popup {
        let (scrolled, whole) = shown.inner;
        let measured = Fit {
            chrome: shown.response.rect.height() - scrolled,
            list: whole,
            most: sizes.changes_list_height,
        };

        ctx.data_mut(|data| data.insert_temp(fit_id, measured));
    }
}

/// [`Glass::raised`] for a popup, which takes its frame before it has a
/// `Ui`.
fn glass(ctx: &Context) -> Glass {
    let tokens = tokens::current(ctx);
    let frame = Frame::new()
        .stroke(Stroke::new(1.0, tokens.outline))
        .corner_radius(CornerRadius::same(POPOVER_RADIUS))
        .inner_margin(tokens.sizes.popover_padding)
        .shadow(ctx.global_style().visuals.popup_shadow);

    Glass::new(frame, frost::raised(ctx)).lit()
}

/// `list` is the list's height before it scrolls. Returns the height the
/// list showed and its whole height.
fn popover(
    ui: &mut Ui,
    changes: &[ChangeView],
    held: Option<&Hold>,
    notes: &[(PackageName, BuildNote)],
    list: f32,
    commands: &CommandSender,
) -> (f32, f32) {
    let ctx = ui.ctx().clone();
    let tokens = tokens::current(&ctx);

    ui.set_width(tokens.sizes.popover_width);
    ui.name_pane(&i18n::text(&ctx, "pane-changes"));
    ui.horizontal(|ui| {
        let name = i18n::text(&ctx, "changes-title");
        let title = ui.label(rich(ui, &name, Weight::Bold, PANE_TITLE, tokens.text));

        apply_focus::hold(ui, &title, &name);

        // One change has nothing to be applied together with.
        if changes.len() < 2 {
            return;
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(rich(
                ui,
                &i18n::text(&ctx, "changes-together"),
                Weight::Plain,
                SMALL,
                tokens.secondary,
            ));
        });
    });
    ui.add_space(tokens.sizes.control_gap);

    let view = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), list));
    let scrolled = show_scroll(ui, egui::ScrollArea::vertical().max_height(list), |ui| {
        rows::list(ui, changes, notes, commands);
        scroll_by_page_keys(ui, view);
    });

    match held {
        Some(pending) => unread(ui, pending, commands),
        None => held::forget(ui.ctx()),
    }

    ui.add_space(tokens.sizes.control_gap);
    let top = ui.cursor().top();
    ui.painter()
        .hline(ui.max_rect().x_range(), top, Stroke::new(1.0, tokens.rule));
    ui.add_space(tokens.sizes.card_gap);

    list_footer(ui, changes.len(), held, commands);

    // egui reports `inner_rect` before it shrinks to a short list.
    let whole = scrolled.content_size.y;
    (scrolled.inner_rect.height().min(whole), whole)
}

/// Clear Queue at the left, Apply at the right. While the build orders of an
/// Apply are read, Cancel beside Apply drops that Apply.
fn list_footer(ui: &mut Ui, count: usize, held: Option<&Hold>, commands: &CommandSender) {
    let ctx = ui.ctx().clone();
    ui.horizontal(|ui| {
        let clear = i18n::text(&ctx, "changes-clear-ask");
        if PillButton::new(&clear, ButtonKind::Soft).show(ui).clicked() {
            commands.send(UiCommand::ClearChanges);
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let text = i18n::text_with(&ctx, "changes-apply-all", &[("count", Arg::from(count))]);
            let apply = apply_pill(ui, &text, held);
            apply_focus::take(&ctx, &apply, held);

            if apply.clicked() {
                commands.send(UiCommand::Apply);
            }

            if held.is_some_and(|hold| hold.reason == HoldReason::Reading) {
                let cancel = i18n::text(&ctx, "changes-cancel-apply");
                if PillButton::new(&cancel, ButtonKind::Soft)
                    .show(ui)
                    .clicked()
                {
                    commands.send(PackagesCommand::CancelApply);
                }
            }
        });
    });
}

/// Whether the popover showed last frame, so a key handled before the
/// footer draws can leave it to the popover.
pub fn popover_shows(ctx: &Context) -> bool {
    let layer = LayerId::new(PopupKind::Popup.order(), popover_id());
    ctx.memory(|memory| memory.areas().is_visible(&layer))
}

/// Where the popover shows, if it does.
pub fn popover_rect(ctx: &Context) -> Option<Rect> {
    popover_shows(ctx)
        .then(|| ctx.memory(|memory| memory.area_rect(popover_id())))
        .flatten()
}

fn popover_id() -> Id {
    Id::unique("toolbox_gui::changes::popover")
}
